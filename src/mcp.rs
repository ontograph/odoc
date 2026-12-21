//! MCP server: five read-only tools over the shared application layer.
//!
//! The index is loaded once per server and reloaded when `CURRENT` changes.
//! Every tool result is structured JSON from [`crate::cli`], bounded by
//! `MAX_RESPONSE_BYTES` with `truncated` flags. Indexing is CLI-only, except
//! the opt-in stdio refresh (`serve --auto-index`, ADR revision 20).

use std::path::Path;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::JsonRpcMessage;
use rmcp::model::{
    CallToolResult, Content, ErrorData, Implementation, ServerCapabilities, ServerInfo,
};
use rmcp::service::{RxJsonRpcMessage, TxJsonRpcMessage};
use rmcp::transport::Transport;
use rmcp::{RoleServer, ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, ReadBuf};
use tokio::sync::Semaphore;

use crate::cite::Citation;
use crate::cli::{
    App, AppError, Bounded, MAX_ARGUMENT_BYTES, MAX_ID_BYTES, MAX_LIST_ITEMS, MAX_RESPONSE_BYTES,
    SearchRequest, check_input_limit, validate_citation_fields, validate_citation_json,
    validate_json_strings,
};
use crate::search::SearchIndex;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ReadRequest {
    /// Chunk id (`path#slug/path~0`), section id (`path#slug/path`) or `path#anchor`.
    pub id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RelatedRequest {
    /// Chunk id whose graph neighbours to list.
    pub chunk_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct VerifyRequest {
    /// Citations exactly as returned by `search` or `read` (at most 100).
    pub citations: Vec<CitationInput>,
}

/// A citation as returned by `search` or `read`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct CitationInput {
    pub generation_id: String,
    /// Repository-relative path.
    pub path: String,
    pub heading_path: Vec<String>,
    pub byte_start: usize,
    pub byte_end: usize,
    pub line_start: usize,
    pub line_end: usize,
    /// SHA-256 of the cited bytes.
    pub sha256: String,
}

impl From<CitationInput> for Citation {
    fn from(c: CitationInput) -> Self {
        Self {
            generation_id: c.generation_id,
            path: c.path,
            heading_path: c.heading_path,
            byte_start: c.byte_start,
            byte_end: c.byte_end,
            line_start: c.line_start,
            line_end: c.line_end,
            sha256: c.sha256,
        }
    }
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct StatusRequest {}

/// Loaded index keyed by generation id.
type IndexSlot = Arc<Mutex<Option<(String, Arc<SearchIndex>)>>>;

#[derive(Clone)]
pub struct OntoDocServer {
    app: Arc<App>,
    index: IndexSlot,
    admission: Arc<Semaphore>,
    /// Process-wide work permits shared by every corpus (HTTP); `None` for stdio.
    global: Option<Arc<Semaphore>>,
    /// Opt-in stdio refresh (ADR revision 20); always `None` over HTTP.
    auto_index: Option<Arc<AutoIndex>>,
    #[cfg(test)]
    work_counts: Arc<WorkCounts>,
    tool_router: Arc<ToolRouter<Self>>,
    /// Set only on the request-local clone used by the tool router.
    request_id: Option<rmcp::model::RequestId>,
}

#[cfg(test)]
#[derive(Default)]
struct WorkCounts {
    spawns: std::sync::atomic::AtomicUsize,
    current_reads: std::sync::atomic::AtomicUsize,
    loads: std::sync::atomic::AtomicUsize,
}

#[cfg(test)]
impl WorkCounts {
    fn snapshot(&self) -> [usize; 3] {
        [&self.spawns, &self.current_reads, &self.loads].map(|count| count.load(Ordering::Relaxed))
    }
}

const MAX_INPUT_BYTES: usize = 128 * 1024;

/// Bounds the actual native line collector before parsing or allocation.
/// Buffered bytes survive cancelled reads, and only one line is forwarded per poll.
struct BoundedInput<R> {
    inner: R,
    pending: [u8; 8192],
    start: usize,
    end: usize,
    line_bytes: usize,
    limit: usize,
    refused: Arc<AtomicBool>,
}

impl<R> BoundedInput<R> {
    fn new(inner: R, limit: usize, refused: Arc<AtomicBool>) -> Self {
        Self {
            inner,
            pending: [0; 8192],
            start: 0,
            end: 0,
            line_bytes: 0,
            limit,
            refused,
        }
    }
}

impl<R: AsyncRead + Unpin> AsyncRead for BoundedInput<R> {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        out: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        let this = self.get_mut();
        if out.remaining() == 0 {
            return Poll::Ready(Ok(()));
        }
        let cap_error = || std::io::Error::other("MCP input exceeds the byte limit");
        if this.refused.load(Ordering::Relaxed) {
            return Poll::Ready(Err(cap_error()));
        }
        if this.start == this.end {
            let mut scratch = [0; 8192];
            let allowance = this.limit - this.line_bytes;
            let count = out.remaining().min(scratch.len()).min(allowance.max(1));
            let mut input = ReadBuf::new(&mut scratch[..count]);
            match Pin::new(&mut this.inner).poll_read(cx, &mut input) {
                Poll::Pending => return Poll::Pending,
                Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
                Poll::Ready(Ok(())) => {}
            }
            let bytes = input.filled();
            if bytes.is_empty() {
                return Poll::Ready(Ok(()));
            }
            if allowance == 0 {
                this.refused.store(true, Ordering::Relaxed);
                return Poll::Ready(Err(cap_error()));
            }
            this.pending[..bytes.len()].copy_from_slice(bytes);
            this.start = 0;
            this.end = bytes.len();
        }
        let pending = &this.pending[this.start..this.end];
        let count = pending
            .iter()
            .position(|b| *b == b'\n')
            .map_or(pending.len(), |i| i + 1)
            .min(out.remaining());
        let bytes = &pending[..count];
        this.line_bytes += count;
        if bytes.last() == Some(&b'\n') {
            this.line_bytes = 0;
        }
        out.put_slice(bytes);
        this.start += count;
        Poll::Ready(Ok(()))
    }
}

fn to_mcp(e: AppError) -> ErrorData {
    let data = Some(serde_json::json!({ "error": e.kind() }));
    match e {
        AppError::ResponseTooLarge => response_cap_error(),
        AppError::InvalidArgument(m) => ErrorData::invalid_params(m, data),
        AppError::NotFound(m) => ErrorData::resource_not_found(m, data),
        e => ErrorData::internal_error(e.public_message(), data),
    }
}

fn validate_tool_arguments(request: &rmcp::model::CallToolRequestParams) -> Result<(), AppError> {
    let mut bytes = 0usize;
    if let Some(arguments) = &request.arguments {
        for (key, value) in arguments {
            bytes = bytes
                .checked_add(key.len())
                .ok_or(crate::store::StoreError::CapExceeded {
                    what: "arguments",
                    cap: MAX_ARGUMENT_BYTES,
                })?;
            check_input_limit(bytes, MAX_ARGUMENT_BYTES, "arguments")?;
            validate_json_strings(value, &mut bytes)?;
        }
        let field_limit = |field, cap| {
            if let Some(value) = arguments.get(field).and_then(serde_json::Value::as_str) {
                check_input_limit(value.len(), cap, "argument field bytes")?;
            }
            Ok::<_, AppError>(())
        };
        match request.name.as_ref() {
            "search" => {
                field_limit("query", crate::cli::MAX_QUERY_BYTES)?;
                field_limit("scope", crate::cli::MAX_QUERY_BYTES)?;
            }
            "read" => field_limit("id", MAX_ID_BYTES)?,
            "related" => field_limit("chunk_id", MAX_ID_BYTES)?,
            "verify" => {
                if let Some(citations) = arguments
                    .get("citations")
                    .and_then(serde_json::Value::as_array)
                {
                    check_input_limit(citations.len(), MAX_LIST_ITEMS, "citations")?;
                    for citation in citations {
                        validate_citation_json(citation)?;
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn structured<T: Bounded>(
    value: Result<T, AppError>,
    id: Option<rmcp::model::RequestId>,
) -> Result<CallToolResult, ErrorData> {
    let mut value = value.map_err(to_mcp)?;
    // Measure the native envelope once, not once per candidate in shrink().
    // The placeholder serializes to `null`; reserve LF on both transports.
    let envelope = rmcp::model::JsonRpcResponse {
        jsonrpc: rmcp::model::JsonRpcVersion2_0,
        id: id.unwrap_or(rmcp::model::RequestId::Number(0)),
        result: (),
    };
    let overhead = serde_json::to_vec(&envelope).map_err(to_mcp_json)?.len() - b"null".len();
    let limit = (MAX_RESPONSE_BYTES - 1).saturating_sub(overhead);
    let result = CallToolResult::structured(serde_json::to_value(&value).map_err(to_mcp_json)?);
    if fits_json(&result, limit) {
        return Ok(result);
    }
    // ADR revision 21: drop `structuredContent` before withholding any text.
    loop {
        let result = text_only(&value).map_err(to_mcp_json)?;
        if fits_json(&result, limit) {
            return Ok(result);
        }
        value
            .shrink(|candidate| Ok(fits_json(&text_only(candidate)?, limit)))
            .map_err(to_mcp)?;
    }
}

/// The text block alone, with the same bytes `CallToolResult::structured` writes.
fn text_only(value: &impl Serialize) -> Result<CallToolResult, serde_json::Error> {
    let json = serde_json::to_value(value)?;
    Ok(CallToolResult::success(vec![Content::text(
        json.to_string(),
    )]))
}

fn to_mcp_json(e: serde_json::Error) -> ErrorData {
    to_mcp(e.into())
}

/// Counts the native serde encoding without allocating an oversized byte buffer.
pub(crate) fn fits_json(value: &impl Serialize, limit: usize) -> bool {
    crate::cli::json_fits(value, limit).unwrap_or(false)
}

fn response_cap_error() -> ErrorData {
    ErrorData::internal_error(
        "Response exceeds the byte limit",
        Some(serde_json::json!({ "error": "cap_exceeded" })),
    )
}

pub(crate) fn cap_error(id: Option<rmcp::model::RequestId>) -> TxJsonRpcMessage<RoleServer> {
    JsonRpcMessage::error(response_cap_error(), id)
}

/// Final stdio boundary; rmcp still owns framing and protocol handling.
struct BoundedTransport<T> {
    inner: T,
    closed: bool,
}

impl<T: Transport<RoleServer, Error = std::io::Error>> Transport<RoleServer>
    for BoundedTransport<T>
{
    type Error = std::io::Error;

    fn send(
        &mut self,
        item: TxJsonRpcMessage<RoleServer>,
    ) -> impl Future<Output = std::io::Result<()>> + Send + 'static {
        let item = if fits_json(&item, MAX_RESPONSE_BYTES - 1) {
            Some(item)
        } else {
            match item {
                JsonRpcMessage::Response(r) => Some(cap_error(Some(r.id))),
                JsonRpcMessage::Error(e) => Some(cap_error(e.id)),
                _ => None,
            }
        };
        let send = item
            .filter(|v| fits_json(v, MAX_RESPONSE_BYTES - 1))
            .map(|v| self.inner.send(v));
        async move {
            match send {
                Some(send) => send.await,
                None => Err(std::io::Error::other("MCP frame exceeds the byte limit")),
            }
        }
    }

    async fn receive(&mut self) -> Option<RxJsonRpcMessage<RoleServer>> {
        if self.closed {
            return None;
        }
        let item = self.inner.receive().await?;
        if let JsonRpcMessage::Request(r) = &item
            && !fits_json(&cap_error(Some(r.id.clone())), MAX_RESPONSE_BYTES - 1)
        {
            // Persist rejection before awaiting close (receive may be cancelled).
            self.closed = true;
            let _ = self.inner.close().await;
            return None;
        }
        Some(item)
    }

    async fn close(&mut self) -> std::io::Result<()> {
        self.closed = true;
        self.inner.close().await
    }
}

/// Upper bound on concurrently admitted tool calls per server.
pub const MAX_PERMITS: usize = 64;

/// Minimum wait after a failed automatic rebuild before the next attempt.
const RETRY_AFTER: std::time::Duration = std::time::Duration::from_secs(30);

/// State of the opt-in stdio refresh (ADR revision 20). The rebuild runs
/// inside the admitted call that needs it; there is no thread or timer.
#[derive(Default)]
struct AutoIndex {
    /// Monotonic time of the last failed rebuild, held in memory only.
    last_failure: Mutex<Option<std::time::Instant>>,
    #[cfg(test)]
    rebuilds: std::sync::atomic::AtomicUsize,
    /// Runs inside the rebuild, before publication, so tests can hold it open.
    #[cfg(test)]
    pause: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl AutoIndex {
    /// No failure yet, or the last one is at least `RETRY_AFTER` old.
    fn due(&self) -> bool {
        self.last_failure
            .lock()
            .is_ok_and(|last| last.is_none_or(|t| t.elapsed() >= RETRY_AFTER))
    }

    /// One build and publication through the CLI path; returns the new id.
    /// Failures and degraded outcomes go to stderr as fixed codes only.
    fn rebuild(&self, app: &App) -> Result<String, AppError> {
        #[cfg(test)]
        {
            self.rebuilds.fetch_add(1, Ordering::Relaxed);
            if let Some(pause) = self.pause.lock().ok().and_then(|mut p| p.take()) {
                pause();
            }
        }
        let result = app.index();
        if let Ok(mut last) = self.last_failure.lock() {
            *last = result.is_err().then(std::time::Instant::now);
        }
        match result {
            Ok(report) => {
                if report.durability != crate::store::Durability::Synced {
                    eprintln!(r#"{{"warning":"auto_index","code":"durability_uncertain"}}"#);
                }
                if report.maintenance == crate::store::Maintenance::Failed {
                    eprintln!(r#"{{"warning":"auto_index","code":"maintenance_failed"}}"#);
                }
                Ok(report.generation_id)
            }
            Err(e) => {
                eprintln!(r#"{{"warning":"auto_index","code":"{}"}}"#, e.kind());
                Err(e)
            }
        }
    }
}

impl OntoDocServer {
    /// One admitted call at a time (the stdio default).
    pub fn new(root: &Path) -> Self {
        Self::build(root, 1)
    }

    /// Admits up to `permits` concurrent calls; `1..=MAX_PERMITS`, else `None`.
    /// Calls beyond the permits fail fast with `busy`; there is no queue.
    pub fn with_permits(root: &Path, permits: usize) -> Option<Self> {
        (1..=MAX_PERMITS)
            .contains(&permits)
            .then(|| Self::build(root, permits))
    }

    /// The stdio server with `--auto-index`: one permit, and a call that finds
    /// no index or a stale one rebuilds it and waits (ADR revision 20).
    pub fn with_auto_index(root: &Path) -> Self {
        Self {
            auto_index: Some(Arc::new(AutoIndex::default())),
            ..Self::build(root, 1)
        }
    }

    fn build(root: &Path, permits: usize) -> Self {
        Self {
            app: Arc::new(App::new(root)),
            index: Arc::new(Mutex::new(None)),
            admission: Arc::new(Semaphore::new(permits)),
            global: None,
            auto_index: None,
            #[cfg(test)]
            work_counts: Arc::new(WorkCounts::default()),
            tool_router: Arc::new(Self::tool_router()),
            request_id: None,
        }
    }

    /// Admission stays owned by the actual blocking work, including CURRENT
    /// reads, reloads, freshness and result serialization. The index mutex
    /// guards only the CURRENT comparison, reload and snapshot; tools then run
    /// on the immutable `Arc` snapshot so admitted calls can overlap.
    async fn blocking<T, F>(&self, f: F) -> Result<CallToolResult, ErrorData>
    where
        T: Bounded + Send + 'static,
        F: FnOnce(&App, &SearchIndex) -> Result<T, AppError> + Send + 'static,
    {
        // Global first, then per corpus; both fail fast and move into the work.
        let global = match &self.global {
            Some(g) => Some(
                g.clone()
                    .try_acquire_owned()
                    .map_err(|_| to_mcp(AppError::Busy))?,
            ),
            None => None,
        };
        let permit = self
            .admission
            .clone()
            .try_acquire_owned()
            .map_err(|_| to_mcp(AppError::Busy))?;
        let app = self.app.clone();
        let slot = self.index.clone();
        let auto = self.auto_index.clone();
        let request_id = self.request_id.clone();
        #[cfg(test)]
        let counts = self.work_counts.clone();
        #[cfg(test)]
        counts.spawns.fetch_add(1, Ordering::Relaxed);
        tokio::task::spawn_blocking(move || {
            let _permits = (global, permit);
            let index = {
                let mut slot = slot.lock().map_err(|_| to_mcp(AppError::Internal))?;
                let load = |slot: &mut Option<(String, Arc<SearchIndex>)>, current: String| {
                    if slot.as_ref().is_none_or(|(id, _)| *id != current) {
                        #[cfg(test)]
                        counts.loads.fetch_add(1, Ordering::Relaxed);
                        let index = Arc::new(app.load_index_for(&current).map_err(to_mcp)?);
                        *slot = Some((current, index));
                    }
                    slot.as_ref()
                        .map(|(_, index)| index.clone())
                        .ok_or_else(|| to_mcp(AppError::Internal))
                };
                #[cfg(test)]
                counts.current_reads.fetch_add(1, Ordering::Relaxed);
                // Opt-in stdio refresh (ADR revision 20), under this call's
                // permit: build when no generation exists; otherwise one
                // freshness check, reused by the handler unless a rebuild ran.
                // Load errors keep their typed error and are never rebuilt.
                if auto.is_some() {
                    app.take_freshness_hint();
                }
                let (current, rebuilt) = match (app.current_id(), &auto) {
                    (Err(AppError::NoIndex(_)), Some(auto)) if auto.due() => {
                        (auto.rebuild(&app).map_err(to_mcp)?, true)
                    }
                    (current, _) => (current.map_err(to_mcp)?, false),
                };
                let mut index = load(&mut slot, current)?;
                if let Some(auto) = &auto
                    && !rebuilt
                {
                    let freshness = app.check_freshness(&index.generation).map_err(to_mcp)?;
                    let rebuilt = (!freshness.is_fresh() && auto.due())
                        .then(|| auto.rebuild(&app).ok())
                        .flatten();
                    match rebuilt {
                        Some(id) => index = load(&mut slot, id)?,
                        // Unchanged generation: the handler reuses this check.
                        None => app
                            .set_freshness_hint(index.generation.generation_id.clone(), freshness),
                    }
                }
                index
            };
            structured(f(&app, &index), request_id)
        })
        .await
        .map_err(|_| to_mcp(AppError::Internal))?
    }
}

#[tool_router]
impl OntoDocServer {
    /// Search documentation. Returns ranked chunks with citations, freshness and
    /// an abstention reason when nothing matches well enough.
    /// Withheld text has tier null, empty text and text_truncated false; citations remain.
    /// Matching is on exact lowercase words; there is no stemming and no stop-word
    /// removal, so prefer distinctive terms the document is likely to contain.
    /// `scope` restricts results to paths with that prefix. `abstention_score` is
    /// always returned; results are withheld only when `threshold` is passed, and
    /// no validated cutoff exists. `unmatched_terms` lists query words found
    /// nowhere in this corpus; when it names your key terms, the corpus may not
    /// cover the question, or it uses other words.
    #[tool(annotations(
        title = "Search documentation",
        read_only_hint = true,
        open_world_hint = false
    ))]
    async fn search(
        &self,
        Parameters(req): Parameters<SearchRequest>,
    ) -> Result<CallToolResult, ErrorData> {
        req.validate().map_err(to_mcp)?;
        self.blocking(move |app, index| app.search(index, &req))
            .await
    }

    /// Read one chunk or section with its citation; truncated true means a text prefix.
    #[tool(annotations(
        title = "Read section or chunk",
        read_only_hint = true,
        open_world_hint = false
    ))]
    async fn read(
        &self,
        Parameters(req): Parameters<ReadRequest>,
    ) -> Result<CallToolResult, ErrorData> {
        check_input_limit(req.id.len(), MAX_ID_BYTES, "id").map_err(to_mcp)?;
        self.blocking(move |app, index| app.read(index, &req.id))
            .await
    }

    /// List graph neighbours (CONTAINS, NEXT, LINKS_TO, MENTIONS) of a chunk.
    /// Chunk and section neighbours carry citations; unresolved code mentions do not.
    /// omitted counts incident edges absent after item and byte bounds.
    #[tool(annotations(
        title = "Related chunks",
        read_only_hint = true,
        open_world_hint = false
    ))]
    async fn related(
        &self,
        Parameters(req): Parameters<RelatedRequest>,
    ) -> Result<CallToolResult, ErrorData> {
        check_input_limit(req.chunk_id.len(), MAX_ID_BYTES, "chunk_id").map_err(to_mcp)?;
        self.blocking(move |app, index| app.related(index, &req.chunk_id))
            .await
    }

    /// Re-check citations against current file bytes: valid, moved, stale or missing.
    #[tool(annotations(
        title = "Verify citations",
        read_only_hint = true,
        open_world_hint = false
    ))]
    async fn verify(
        &self,
        Parameters(req): Parameters<VerifyRequest>,
    ) -> Result<CallToolResult, ErrorData> {
        check_input_limit(req.citations.len(), MAX_LIST_ITEMS, "citations").map_err(to_mcp)?;
        let mut bytes = 0usize;
        for citation in &req.citations {
            let count = validate_citation_fields(
                &citation.generation_id,
                &citation.path,
                &citation.heading_path,
                &citation.sha256,
            )
            .map_err(to_mcp)?;
            bytes = bytes.checked_add(count).ok_or_else(|| {
                to_mcp(
                    crate::store::StoreError::CapExceeded {
                        what: "arguments",
                        cap: MAX_ARGUMENT_BYTES,
                    }
                    .into(),
                )
            })?;
            check_input_limit(bytes, MAX_ARGUMENT_BYTES, "arguments").map_err(to_mcp)?;
        }
        let citations: Vec<Citation> = req.citations.into_iter().map(Citation::from).collect();
        self.blocking(move |app, index| app.verify_index(index, &citations))
            .await
    }

    /// Index generation, counts, freshness (added/removed/modified paths) and diagnostics.
    #[tool(annotations(title = "Index status", read_only_hint = true, open_world_hint = false))]
    async fn status(
        &self,
        Parameters(_req): Parameters<StatusRequest>,
    ) -> Result<CallToolResult, ErrorData> {
        self.blocking(|app, index| app.status(index)).await
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for OntoDocServer {
    async fn call_tool(
        &self,
        request: rmcp::model::CallToolRequestParams,
        context: rmcp::service::RequestContext<RoleServer>,
    ) -> Result<CallToolResult, ErrorData> {
        validate_tool_arguments(&request).map_err(to_mcp)?;
        // Share the corpus, permits and router, never an ID between requests.
        let scoped = Self {
            request_id: Some(context.id.clone()),
            ..self.clone()
        };
        let context = rmcp::handler::server::tool::ToolCallContext::new(&scoped, request, context);
        self.tool_router.call(context).await
    }

    fn get_info(&self) -> ServerInfo {
        let refresh = if self.auto_index.is_some() {
            " This server maintains its own index store in `.ontodoc/`: a call that finds \
             the index missing or stale rebuilds it and waits."
        } else {
            ""
        };
        ServerInfo::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("ontodoc", env!("CARGO_PKG_VERSION")))
            .with_instructions(format!(
                "Read-only documentation search with citations. Use `search`, then `read` or \
                 `related`; check quotes with `verify` (max {MAX_LIST_ITEMS} citations). \
                 Search may withhold text (tier null, empty text, text_truncated false) while \
                 retaining citations. Read may return a prefix with truncated true. \
                 Related omitted counts incident edges absent after item and byte bounds. \
                 Search matches exact words without stemming; rephrase with terms from \
                 the expected text when results miss. \
                 `unmatched_terms` lists query words absent from the whole corpus. \
                 Every result carries its JSON as text; `structuredContent` repeats it \
                 only when both copies fit the response bound. \
                 Results may be stale when `fresh` is false; run `ontodoc index` to refresh.{refresh}"
            ))
    }
}

/// Maximum folder corpora served from one `docs_share` directory.
pub const MAX_CORPORA: usize = 32;
/// Maximum `docs_share` entries examined during discovery, files included.
pub const MAX_ENTRIES: usize = 4096;

/// Startup refusal while building the folder registry.
#[derive(Debug, thiserror::Error)]
pub enum RegistryError {
    #[error("docs_share directory is unavailable")]
    Unavailable(#[source] std::io::Error),
    #[error("folder name is not a single URL-safe path segment: {0:?}")]
    InvalidName(std::ffi::OsString),
    #[error("folder entry is a symlink or not a directory: {0}")]
    NotDirectory(String),
    #[error("more than {MAX_CORPORA} corpus folders")]
    TooMany,
    #[error("more than {MAX_ENTRIES} docs_share entries")]
    TooManyEntries,
    #[error("per-corpus permits must be 1..={MAX_PERMITS}")]
    InvalidPermits,
}

/// Independent per-folder MCP servers discovered once at startup. Each
/// immediate real subdirectory is one corpus with its own `.ontodoc` store,
/// `App` and index slot; nothing is merged, shared or auto-indexed, and an
/// unknown name never falls back to another corpus.
pub struct Registry {
    servers: Vec<(String, OntoDocServer)>,
}

impl Registry {
    pub fn discover(docs_share: &Path) -> Result<Self, RegistryError> {
        Self::discover_with(docs_share, 1, None)
    }

    /// Discovery for a shared listener: `per_corpus` permits per folder plus
    /// one process-wide `global` semaphore that every corpus draws from.
    pub fn discover_with(
        docs_share: &Path,
        per_corpus: usize,
        global: Option<Arc<Semaphore>>,
    ) -> Result<Self, RegistryError> {
        if !(1..=MAX_PERMITS).contains(&per_corpus) {
            return Err(RegistryError::InvalidPermits);
        }
        let mut names = Vec::new();
        let entries = std::fs::read_dir(docs_share).map_err(RegistryError::Unavailable)?;
        for (seen, entry) in entries.enumerate() {
            if seen == MAX_ENTRIES {
                return Err(RegistryError::TooManyEntries);
            }
            let entry = entry.map_err(RegistryError::Unavailable)?;
            let raw = entry.file_name();
            // `file_type` does not follow symlinks. Classify before naming:
            // plain files are not corpora; links and special entries refuse.
            let kind = entry.file_type().map_err(RegistryError::Unavailable)?;
            if kind.is_file() {
                continue;
            }
            let display = raw.to_string_lossy().into_owned();
            if !kind.is_dir() {
                return Err(RegistryError::NotDirectory(display));
            }
            // A version-control or store directory is metadata, not a corpus.
            if raw == ".git" || raw == ".ontodoc" {
                continue;
            }
            let name = raw
                .to_str()
                .filter(|n| valid_segment(n))
                .ok_or_else(|| RegistryError::InvalidName(raw.clone()))?
                .to_string();
            if names.len() == MAX_CORPORA {
                return Err(RegistryError::TooMany);
            }
            names.push(name);
        }
        names.sort();
        let servers = names
            .into_iter()
            .map(|name| {
                let mut server = OntoDocServer::build(&docs_share.join(&name), per_corpus);
                server.global = global.clone();
                (name, server)
            })
            .collect();
        Ok(Self { servers })
    }

    /// Sorted `(name, server)` pairs.
    pub fn servers(&self) -> impl Iterator<Item = (&str, &OntoDocServer)> {
        self.servers
            .iter()
            .map(|(name, server)| (name.as_str(), server))
    }

    /// Sorted endpoint names.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.servers.iter().map(|(name, _)| name.as_str())
    }

    /// Exact, case-sensitive lookup; there is no alias or default corpus.
    pub fn get(&self, name: &str) -> Option<&OntoDocServer> {
        self.servers
            .binary_search_by(|(n, _)| n.as_str().cmp(name))
            .ok()
            .map(|i| &self.servers[i].1)
    }
}

/// A UTF-8 folder name kept verbatim as the endpoint key (the listener
/// percent-encodes it as one segment). Refuses only names that cannot be one
/// lossless segment: dot segments, separators, NUL/control characters or
/// more than 255 bytes. Non-UTF-8 names refuse rather than being altered.
fn valid_segment(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && name != "."
        && name != ".."
        && !name
            .chars()
            .any(|c| c == '/' || c == '\\' || c.is_control())
}

/// Serves MCP over stdio until the client disconnects. Stdout carries only
/// protocol frames.
pub async fn serve_stdio(root: &Path, auto_index: bool) -> std::io::Result<()> {
    let (input, output) = rmcp::transport::stdio();
    let refused = Arc::new(AtomicBool::new(false));
    let input = BoundedInput::new(input, MAX_INPUT_BYTES, refused.clone());
    let server = if auto_index {
        OntoDocServer::with_auto_index(root)
    } else {
        OntoDocServer::new(root)
    };
    let service = server
        .serve(BoundedTransport {
            inner: rmcp::transport::async_rw::AsyncRwTransport::new_server(input, output),
            closed: false,
        })
        .await
        .map_err(|_| std::io::Error::other("MCP initialization failed"))?;
    service
        .waiting()
        .await
        .map_err(|_| std::io::Error::other("MCP session failed"))?;
    if refused.load(Ordering::Relaxed) {
        return Err(std::io::Error::other("MCP input exceeds the byte limit"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncReadExt;

    #[test]
    fn structured_content_is_dropped_before_text_is_withheld() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("a.md"), "# A\n\nalpha\n").unwrap();
        let app = App::new(root.path());
        app.index().unwrap();
        let index = app.load_index().unwrap();
        let read = |n: usize| {
            let mut r = app.read(&index, "a.md#a").unwrap();
            r.text = "x".repeat(n);
            r
        };
        let text = |r: &CallToolResult| r.content[0].as_text().unwrap().text.clone();
        let both = structured(Ok(read(10)), None).unwrap();
        assert_eq!(
            both.structured_content.as_ref().unwrap().to_string(),
            text(&both)
        );
        // Each copy fits alone (~70 KB); both together exceed 128 KiB.
        let once = structured(Ok(read(70_000)), None).unwrap();
        assert!(once.structured_content.is_none());
        let body: serde_json::Value = serde_json::from_str(&text(&once)).unwrap();
        assert_eq!(body["truncated"], false);
        assert_eq!(body["text"].as_str().unwrap().len(), 70_000);
        assert!(fits_json(&once, MAX_RESPONSE_BYTES));
        // Above one copy's room, the text-only result is truncated as before.
        let cut = structured(Ok(read(200_000)), None).unwrap();
        assert!(cut.structured_content.is_none());
        let body: serde_json::Value = serde_json::from_str(&text(&cut)).unwrap();
        assert_eq!(body["truncated"], true);
        assert!(fits_json(&cut, MAX_RESPONSE_BYTES));
    }

    #[test]
    fn mcp_sizing_matches_native_bytes_and_refuses_serializer_errors() {
        let value = serde_json::json!({"text":"é\u{1}\"\\"});
        let len = serde_json::to_vec(&value).unwrap().len();
        for limit in [0, len - 1, len, len + 1] {
            assert_eq!(fits_json(&value, limit), len <= limit);
        }
        struct Bad;
        impl Serialize for Bad {
            fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
                Err(serde::ser::Error::custom("serializer failure"))
            }
        }
        for limit in [0, usize::MAX] {
            assert!(!fits_json(&("prefix", Bad), limit));
        }
    }

    #[test]
    fn decoded_admission_counts_unknown_keys_values_and_utf8_bytes() {
        let request = |arguments| {
            serde_json::from_value::<rmcp::model::CallToolRequestParams>(
                serde_json::json!({"name":"status", "arguments":arguments}),
            )
            .unwrap()
        };
        let exact =
            request(serde_json::json!({"x": "é".repeat((MAX_ARGUMENT_BYTES - 1) / 2), "": "x"}));
        validate_tool_arguments(&exact).unwrap();
        let nested = request(
            serde_json::json!({"unknown": [{"also_unknown": "x".repeat(MAX_ARGUMENT_BYTES)}]}),
        );
        assert_eq!(
            validate_tool_arguments(&nested).unwrap_err().kind(),
            "cap_exceeded"
        );
        let key = "x".repeat(MAX_ARGUMENT_BYTES);
        validate_tool_arguments(&request(serde_json::json!({key: null}))).unwrap();
        let key = "x".repeat(MAX_ARGUMENT_BYTES + 1);
        assert_eq!(
            validate_tool_arguments(&request(serde_json::json!({key: null})))
                .unwrap_err()
                .kind(),
            "cap_exceeded"
        );
    }

    #[tokio::test]
    async fn oversized_error_preserves_exact_id_at_final_transport_boundary() {
        struct Capture(Arc<Mutex<Option<TxJsonRpcMessage<RoleServer>>>>);
        impl Transport<RoleServer> for Capture {
            type Error = std::io::Error;
            fn send(
                &mut self,
                message: TxJsonRpcMessage<RoleServer>,
            ) -> impl Future<Output = std::io::Result<()>> + Send + 'static {
                *self.0.lock().unwrap() = Some(message);
                std::future::ready(Ok(()))
            }
            async fn receive(&mut self) -> Option<RxJsonRpcMessage<RoleServer>> {
                None
            }
            async fn close(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let base = serde_json::to_vec(&cap_error(Some(rmcp::model::RequestId::String("".into()))))
            .unwrap()
            .len()
            + 1;
        let room = MAX_RESPONSE_BYTES - base;
        let id = rmcp::model::RequestId::String(
            format!("{}{}", "\u{1}".repeat(room / 6), "x".repeat(room % 6)).into(),
        );
        let expected = cap_error(Some(id.clone()));
        assert_eq!(
            serde_json::to_vec(&expected).unwrap().len() + 1,
            MAX_RESPONSE_BYTES
        );
        let capture = Arc::new(Mutex::new(None));
        let mut transport = BoundedTransport {
            inner: Capture(capture.clone()),
            closed: false,
        };
        transport
            .send(JsonRpcMessage::error(
                ErrorData::internal_error("x".repeat(MAX_RESPONSE_BYTES), None),
                Some(id),
            ))
            .await
            .unwrap();
        assert_eq!(
            serde_json::to_value(capture.lock().unwrap().as_ref().unwrap()).unwrap(),
            serde_json::to_value(expected).unwrap()
        );
    }

    #[tokio::test]
    async fn raw_input_counts_complete_lines_and_unterminated_eof() {
        for bytes in [b"abcd".as_slice(), b"abc\n", b"ab\r\n", b"abc\nabc\n"] {
            let flag = Arc::new(AtomicBool::new(false));
            let mut input = BoundedInput::new(bytes, 4, flag.clone());
            let mut read = Vec::new();
            input.read_to_end(&mut read).await.unwrap();
            assert_eq!(read, bytes);
            assert!(!flag.load(Ordering::Relaxed));
        }
        for bytes in [b"abcde".as_slice(), b"abcd\n", b"abc\r\n"] {
            let flag = Arc::new(AtomicBool::new(false));
            let mut input = BoundedInput::new(bytes, 4, flag.clone());
            let mut read = Vec::new();
            assert!(input.read_to_end(&mut read).await.is_err());
            assert_eq!(read, bytes[..4]);
            assert!(flag.load(Ordering::Relaxed));
            assert!(input.read_u8().await.is_err());
            assert_eq!(input.read(&mut []).await.unwrap(), 0);
        }
        // The first read buffers bytes past a short line. They must remain
        // charged to the following line, whose detection byte is not forwarded.
        let flag = Arc::new(AtomicBool::new(false));
        let mut input = BoundedInput::new(b"a\nabcde".as_slice(), 4, flag.clone());
        let mut read = Vec::new();
        assert!(input.read_to_end(&mut read).await.is_err());
        assert_eq!(read, b"a\nabcd");
        assert!(flag.load(Ordering::Relaxed));
    }

    #[tokio::test]
    async fn raw_input_preserves_pending_and_cancelled_read_state() {
        let (mut writer, reader) = tokio::io::duplex(32);
        let flag = Arc::new(AtomicBool::new(false));
        let mut input = BoundedInput::new(reader, 4, flag.clone());
        use tokio::io::AsyncWriteExt;
        writer.write_all(b"abc").await.unwrap();
        let mut prefix = [0; 3];
        input.read_exact(&mut prefix).await.unwrap();
        let mut byte = [0];
        {
            let read = input.read(&mut byte);
            let mut read = std::pin::pin!(read);
            std::future::poll_fn(|cx| {
                assert!(read.as_mut().poll(cx).is_pending());
                Poll::Ready(())
            })
            .await;
        }
        assert_eq!(input.line_bytes, 3);
        writer.write_all(b"dX").await.unwrap();
        assert_eq!(input.read(&mut byte).await.unwrap(), 1);
        assert_eq!(byte, *b"d");
        assert!(input.read(&mut byte).await.is_err());
        assert!(flag.load(Ordering::Relaxed));
    }

    #[tokio::test]
    async fn native_transport_never_receives_the_overflow_byte() {
        // A malformed exact-cap line reaches native parsing, but cap+1 never does.
        for bytes in [b"xxxx".as_slice(), b"xxxxx"] {
            let flag = Arc::new(AtomicBool::new(false));
            let input = BoundedInput::new(bytes, 4, flag.clone());
            let mut transport =
                rmcp::transport::async_rw::AsyncRwTransport::new_server(input, tokio::io::sink());
            assert!(transport.receive().await.is_none());
            assert_eq!(flag.load(Ordering::Relaxed), bytes.len() > 4);
        }
    }

    #[tokio::test]
    async fn all_handlers_refuse_busy_before_current_io() {
        let root = tempfile::tempdir().unwrap();
        let server = OntoDocServer::new(root.path());
        let _permit = server.admission.clone().try_acquire_owned().unwrap();
        let expected = to_mcp(AppError::Busy);
        assert_eq!(
            server
                .status(Parameters(StatusRequest {}))
                .await
                .unwrap_err(),
            expected
        );
        assert_eq!(
            server
                .read(Parameters(ReadRequest { id: "x".into() }))
                .await
                .unwrap_err(),
            expected
        );
        assert_eq!(
            server
                .related(Parameters(RelatedRequest {
                    chunk_id: "x".into()
                }))
                .await
                .unwrap_err(),
            expected
        );
        let request = serde_json::from_value(serde_json::json!({"query":"x"})).unwrap();
        assert_eq!(
            server.search(Parameters(request)).await.unwrap_err(),
            expected
        );
        assert_eq!(
            server
                .verify(Parameters(VerifyRequest { citations: vec![] }))
                .await
                .unwrap_err(),
            expected
        );
        assert!(server.index.lock().unwrap().is_none());
        assert_eq!(server.work_counts.snapshot(), [0; 3]);
    }

    #[tokio::test]
    async fn field_caps_precede_admission_and_missing_index() {
        let root = tempfile::tempdir().unwrap();
        let server = OntoDocServer::new(root.path());
        let _permit = server.admission.clone().try_acquire_owned().unwrap();
        let expected = to_mcp(check_input_limit(MAX_ID_BYTES + 1, MAX_ID_BYTES, "id").unwrap_err());
        assert_eq!(
            server
                .read(Parameters(ReadRequest {
                    id: "x".repeat(MAX_ID_BYTES + 1)
                }))
                .await
                .unwrap_err(),
            expected
        );
        assert_eq!(
            server
                .related(Parameters(RelatedRequest {
                    chunk_id: "x".repeat(MAX_ID_BYTES + 1)
                }))
                .await
                .unwrap_err()
                .data,
            expected.data
        );
        let request =
            serde_json::from_value(serde_json::json!({"query":"x".repeat(4097)})).unwrap();
        assert_ne!(
            server.search(Parameters(request)).await.unwrap_err(),
            to_mcp(AppError::Busy)
        );
        let citations = (0..=MAX_LIST_ITEMS)
            .map(|_| CitationInput {
                generation_id: "0".repeat(64),
                path: "a.md".into(),
                heading_path: vec![],
                byte_start: 0,
                byte_end: 0,
                line_start: 1,
                line_end: 1,
                sha256: "0".repeat(64),
            })
            .collect();
        assert_ne!(
            server
                .verify(Parameters(VerifyRequest { citations }))
                .await
                .unwrap_err(),
            to_mcp(AppError::Busy)
        );
        assert!(server.index.lock().unwrap().is_none());
        assert_eq!(server.work_counts.snapshot(), [0; 3]);
    }

    #[tokio::test]
    async fn native_argument_caps_precede_typed_conversion_and_all_work() {
        let root = tempfile::tempdir().unwrap();
        let server = OntoDocServer::new(root.path());
        let (server_io, client_io) = tokio::io::duplex(1 << 20);
        let service = tokio::spawn(server.clone().serve(server_io));
        let client = ().serve(client_io).await.unwrap();
        let running = service.await.unwrap().unwrap();
        let _permit = server.admission.clone().try_acquire_owned().unwrap();
        for (name, arguments, kind) in [
            (
                "status",
                serde_json::json!({"unknown":"x".repeat(MAX_ARGUMENT_BYTES)}),
                "cap_exceeded",
            ),
            (
                "search",
                serde_json::json!({"scope":"x".repeat(4097)}),
                "cap_exceeded",
            ),
            (
                "read",
                serde_json::json!({"id":"x".repeat(MAX_ID_BYTES+1)}),
                "cap_exceeded",
            ),
            (
                "related",
                serde_json::json!({"chunk_id":"x".repeat(MAX_ID_BYTES+1)}),
                "cap_exceeded",
            ),
            (
                "verify",
                serde_json::json!({"citations":vec![serde_json::json!({});101]}),
                "cap_exceeded",
            ),
            (
                "verify",
                serde_json::json!({"citations":[{"heading_path":vec!["";65]}]}),
                "cap_exceeded",
            ),
            (
                "verify",
                serde_json::json!({"citations":[{"path":"x".repeat(4097)}]}),
                "cap_exceeded",
            ),
            (
                "verify",
                serde_json::json!({"citations":[{"sha256":"A".repeat(64)}]}),
                "invalid_argument",
            ),
        ] {
            let request = rmcp::model::CallToolRequestParams::new(name)
                .with_arguments(arguments.as_object().unwrap().clone());
            let rmcp::ServiceError::McpError(error) = client.call_tool(request).await.unwrap_err()
            else {
                panic!("expected typed refusal");
            };
            assert_eq!(error.data.unwrap()["error"], kind, "{name}");
        }
        assert_eq!(server.work_counts.snapshot(), [0; 3]);
        assert!(server.index.lock().unwrap().is_none());
        client.cancel().await.unwrap();
        running.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn cancelled_waiter_and_server_drop_keep_actual_work_admitted() {
        let root = tempfile::tempdir().unwrap();
        App::new(root.path()).index().unwrap();
        let server = OntoDocServer::new(root.path());
        let observer = server.clone();
        let (entered_tx, entered_rx) = tokio::sync::oneshot::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        let waiter = tokio::spawn(async move {
            server
                .blocking::<crate::cli::StatusResponse, _>(move |app, index| {
                    entered_tx.send(()).unwrap();
                    release_rx.recv().unwrap();
                    app.status(index)
                })
                .await
        });
        entered_rx.await.unwrap();
        waiter.abort();
        assert!(waiter.await.unwrap_err().is_cancelled());
        // Tool work runs on a snapshot; the cache lock is free but the
        // permit still belongs to the surviving work.
        assert!(observer.index.try_lock().unwrap().is_some());
        assert_eq!(
            observer
                .status(Parameters(StatusRequest {}))
                .await
                .unwrap_err(),
            to_mcp(AppError::Busy)
        );
        let admission = observer.admission.clone();
        let index = observer.index.clone();
        drop(observer);
        assert_eq!(admission.available_permits(), 0);
        release_tx.send(()).unwrap();
        // Awaiting admission is test synchronization only; production never queues.
        let _permit = admission.acquire().await.unwrap();
        assert!(index.try_lock().unwrap().is_some());
    }

    #[tokio::test]
    async fn cancelled_cold_reload_keeps_admission_before_current_and_cache_mutation() {
        let root = tempfile::tempdir().unwrap();
        App::new(root.path()).index().unwrap();
        let server = OntoDocServer::new(root.path());
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        {
            // Hold the actual mutation lock to stop the worker before CURRENT.
            let slot = server.index.lock().unwrap();
            let calls = calls.clone();
            let mut work = Box::pin(server.blocking::<crate::cli::StatusResponse, _>(
                move |app, index| {
                    calls.fetch_add(1, Ordering::Relaxed);
                    app.status(index)
                },
            ));
            let mut context = Context::from_waker(std::task::Waker::noop());
            assert!(work.as_mut().poll(&mut context).is_pending());
            drop(work);
            assert_eq!(server.admission.available_permits(), 0);
            // If CURRENT had been read outside the lock/worker, the previously
            // valid generation could be loaded and the tool would run.
            std::fs::write(root.path().join(".ontodoc/CURRENT"), "0".repeat(64)).unwrap();
            assert!(slot.is_none());
        }
        let _permit = server.admission.acquire().await.unwrap();
        assert_eq!(calls.load(Ordering::Relaxed), 0);
        assert!(server.index.try_lock().unwrap().is_none());
    }

    #[test]
    fn runtime_shutdown_keeps_admission_until_worker_stops() {
        let root = tempfile::tempdir().unwrap();
        App::new(root.path()).index().unwrap();
        let server = OntoDocServer::new(root.path());
        let worker = server.clone();
        let (entered_tx, entered_rx) = tokio::sync::oneshot::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async move {
            let waiter = tokio::spawn(async move {
                worker
                    .blocking::<crate::cli::StatusResponse, _>(move |app, index| {
                        entered_tx.send(()).unwrap();
                        release_rx.recv().unwrap();
                        app.status(index)
                    })
                    .await
            });
            entered_rx.await.unwrap();
            waiter.abort();
            assert!(waiter.await.unwrap_err().is_cancelled());
        });
        runtime.shutdown_background();
        assert_eq!(server.admission.available_permits(), 0);
        assert!(server.index.try_lock().unwrap().is_some());
        release_tx.send(()).unwrap();
        let replacement = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        replacement.block_on(async {
            let _permit = server.admission.acquire().await.unwrap();
            assert!(server.index.try_lock().unwrap().is_some());
        });
    }

    #[tokio::test]
    async fn shared_global_permits_bound_work_across_corpora_before_any_io() {
        let share = tempfile::tempdir().unwrap();
        for name in ["a", "b", "c"] {
            std::fs::create_dir(share.path().join(name)).unwrap();
        }
        assert!(matches!(
            Registry::discover_with(share.path(), 0, None),
            Err(RegistryError::InvalidPermits)
        ));
        let global = Arc::new(Semaphore::new(4));
        let registry = Registry::discover_with(share.path(), 2, Some(global.clone())).unwrap();
        let a = registry.get("a").unwrap();
        let b = registry.get("b").unwrap();
        let c = registry.get("c").unwrap();
        // Per corpus: 2 permits; corpora do not share them.
        assert_eq!(a.admission.available_permits(), 2);
        assert!(!Arc::ptr_eq(&a.admission, &b.admission));
        // Hold all 4 global permits through corpora a and b.
        let held: Vec<_> = (0..2)
            .flat_map(|_| {
                [
                    global.clone().try_acquire_owned().unwrap(),
                    global.clone().try_acquire_owned().unwrap(),
                ]
            })
            .collect();
        assert_eq!(held.len(), 4);
        // Corpus c still has per-corpus room, but the global bound refuses it
        // before CURRENT reads, reloads or spawns, and takes no c permit.
        let err = c.status(Parameters(StatusRequest {})).await.unwrap_err();
        assert_eq!(err, to_mcp(AppError::Busy));
        assert_eq!(c.admission.available_permits(), 2);
        assert_eq!(c.work_counts.snapshot(), [0; 3]);
        drop(held);
        // With global room, c proceeds to real work (no index: typed error).
        let err = c.status(Parameters(StatusRequest {})).await.unwrap_err();
        assert_ne!(err, to_mcp(AppError::Busy));
        assert_eq!(global.available_permits(), 4);
    }

    #[tokio::test]
    async fn shared_global_and_per_corpus_permits_refuse_then_restore() {
        use crate::http::{CORPUS_WORK_PERMITS, GLOBAL_WORK_PERMITS};
        use std::time::Duration;

        let share = tempfile::tempdir().unwrap();
        for name in ["a", "b", "c"] {
            let root = share.path().join(name);
            std::fs::create_dir(&root).unwrap();
            std::fs::write(root.join("doc.md"), name).unwrap();
            App::new(&root).index().unwrap();
        }
        let global = Arc::new(Semaphore::new(GLOBAL_WORK_PERMITS));
        let registry =
            Registry::discover_with(share.path(), CORPUS_WORK_PERMITS, Some(global.clone()))
                .unwrap();
        let [a, b, c] = ["a", "b", "c"].map(|name| registry.get(name).unwrap());

        // Signal only after both permits and the snapshot are in the worker.
        // Dropping the release sender also unblocks the worker on test failure.
        let hold = |server: &OntoDocServer| {
            let server = server.clone();
            async move {
                let (entered, ready) = tokio::sync::oneshot::channel();
                let (release, gate) = std::sync::mpsc::channel();
                let job = tokio::spawn(async move {
                    server
                        .blocking::<crate::cli::StatusResponse, _>(move |app, index| {
                            entered.send(()).map_err(|_| AppError::Internal)?;
                            gate.recv_timeout(Duration::from_secs(15))
                                .map_err(|_| AppError::Internal)?;
                            app.status(index)
                        })
                        .await
                });
                ready.await.unwrap();
                (release, job)
            }
        };
        tokio::time::timeout(Duration::from_secs(10), async {
            let (release, first) = hold(a).await;
            let second = hold(a).await;
            assert_eq!(global.available_permits(), 2);
            assert_eq!(a.admission.available_permits(), 0);
            let busy = to_mcp(AppError::Busy);
            assert_eq!(
                a.status(Parameters(StatusRequest {})).await.unwrap_err(),
                busy
            );
            assert_eq!(a.work_counts.snapshot(), [2, 2, 1]);
            b.status(Parameters(StatusRequest {})).await.unwrap();
            assert_eq!(b.work_counts.snapshot(), [1, 1, 1]);
            assert_eq!(global.available_permits(), 2);

            let remaining = [second, hold(b).await, hold(b).await];
            assert_eq!(global.available_permits(), 0);
            assert_eq!(b.admission.available_permits(), 0);
            assert_eq!(
                c.status(Parameters(StatusRequest {})).await.unwrap_err(),
                busy
            );
            assert_eq!(c.admission.available_permits(), 2);
            assert_eq!(c.work_counts.snapshot(), [0; 3]);

            release.send(()).unwrap();
            first.await.unwrap().unwrap();
            assert_eq!(global.available_permits(), 1);
            c.status(Parameters(StatusRequest {})).await.unwrap();
            assert_eq!(c.work_counts.snapshot(), [1, 1, 1]);
            for (release, job) in remaining {
                release.send(()).unwrap();
                job.await.unwrap().unwrap();
            }
            assert_eq!(global.available_permits(), 4);
            for server in [a, b, c] {
                assert_eq!(server.admission.available_permits(), 2);
            }
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn admitted_calls_overlap_on_one_snapshot_and_excess_is_busy() {
        let root = tempfile::tempdir().unwrap();
        App::new(root.path()).index().unwrap();
        assert!(OntoDocServer::with_permits(root.path(), 0).is_none());
        assert!(OntoDocServer::with_permits(root.path(), MAX_PERMITS + 1).is_none());
        let server = OntoDocServer::with_permits(root.path(), 2).unwrap();
        // Both workers wait at one rendezvous that only opens if they run at
        // once. The wait is bounded inside the worker, so a serialized
        // regression fails the test instead of hanging runtime teardown.
        let arrived = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let spawn = |server: OntoDocServer| {
            let arrived = arrived.clone();
            tokio::spawn(async move {
                server
                    .blocking::<crate::cli::StatusResponse, _>(move |app, index| {
                        arrived.fetch_add(1, Ordering::SeqCst);
                        let deadline =
                            std::time::Instant::now() + std::time::Duration::from_secs(10);
                        while arrived.load(Ordering::SeqCst) < 2 {
                            if std::time::Instant::now() > deadline {
                                return Err(AppError::Internal);
                            }
                            std::thread::sleep(std::time::Duration::from_millis(1));
                        }
                        app.status(index)
                    })
                    .await
            })
        };
        let (a, b) = (spawn(server.clone()), spawn(server.clone()));
        let (a, b) = (a.await.unwrap(), b.await.unwrap());
        assert!(a.is_ok() && b.is_ok(), "admitted calls did not overlap");
        // One shared load served both calls.
        assert_eq!(server.work_counts.snapshot(), [2, 2, 1]);

        // Holding both permits, a third call is refused before any work.
        let _held = server
            .admission
            .clone()
            .acquire_many_owned(2)
            .await
            .unwrap();
        assert_eq!(
            server
                .status(Parameters(StatusRequest {}))
                .await
                .unwrap_err(),
            to_mcp(AppError::Busy)
        );
        assert_eq!(server.work_counts.snapshot(), [2, 2, 1]);
    }

    #[tokio::test]
    async fn in_flight_snapshot_finishes_while_later_calls_see_new_generation() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("a.md"), "# A\n\nold\n").unwrap();
        let app = App::new(root.path());
        app.index().unwrap();
        let old = app.current_id().unwrap();
        let server = OntoDocServer::with_permits(root.path(), 2).unwrap();
        let (entered_tx, entered_rx) = tokio::sync::oneshot::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
        let worker = server.clone();
        let in_flight = tokio::spawn(async move {
            worker
                .blocking::<crate::cli::StatusResponse, _>(move |app, index| {
                    entered_tx.send(()).unwrap();
                    // Bounded so a blocked later call cannot hang teardown.
                    release_rx
                        .recv_timeout(std::time::Duration::from_secs(10))
                        .map_err(|_| AppError::Internal)?;
                    app.status(index)
                })
                .await
        });
        entered_rx.await.unwrap();
        // Publish a new generation while the first call holds its snapshot.
        std::fs::write(root.path().join("a.md"), "# A\n\nnew\n").unwrap();
        app.index().unwrap();
        let new = app.current_id().unwrap();
        assert_ne!(old, new);
        let generation = |r: CallToolResult| r.structured_content.unwrap()["generation_id"].clone();
        let later = server.status(Parameters(StatusRequest {})).await.unwrap();
        assert_eq!(generation(later), serde_json::json!(new));
        release_tx.send(()).unwrap();
        let first = in_flight.await.unwrap().unwrap();
        assert_eq!(generation(first), serde_json::json!(old));
        // A broken CURRENT is refused for every later call; the cached old
        // or new index is never served as current.
        std::fs::write(root.path().join(".ontodoc/CURRENT"), "0".repeat(64)).unwrap();
        assert!(server.status(Parameters(StatusRequest {})).await.is_err());
    }

    fn auto_rebuilds(server: &OntoDocServer) -> usize {
        server
            .auto_index
            .as_ref()
            .unwrap()
            .rebuilds
            .load(Ordering::Relaxed)
    }

    fn status_json(result: CallToolResult) -> serde_json::Value {
        result.structured_content.unwrap()
    }

    /// Holds the publication lock the way a second publisher would.
    fn hold_store_lock(root: &Path) -> std::fs::File {
        std::fs::create_dir_all(root.join(".ontodoc")).unwrap();
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(root.join(".ontodoc/index.lock"))
            .unwrap();
        file.try_lock().unwrap();
        file
    }

    #[tokio::test]
    async fn publication_root_stays_with_server_after_directory_replacement() {
        use std::fs;

        for existing in [false, true] {
            let tmp = tempfile::tempdir().unwrap();
            let root = tmp.path().join("docs");
            let moved = tmp.path().join("moved");
            fs::create_dir(&root).unwrap();
            fs::write(root.join("a.md"), "# A\n\noriginal\n").unwrap();
            let server = OntoDocServer::with_auto_index(&root);
            if existing {
                server.status(Parameters(StatusRequest {})).await.unwrap();
            }
            fs::rename(&root, &moved).unwrap();
            fs::create_dir(&root).unwrap();
            fs::write(root.join("a.md"), "# B\n\nreplacement\n").unwrap();
            let replacement = App::new(&root);
            let before = replacement.index().unwrap().generation_id;
            let history = fs::read(root.join(".ontodoc/HISTORY")).unwrap();
            fs::write(moved.join("a.md"), "# A\n\nupdated\n").unwrap();
            let result = server.status(Parameters(StatusRequest {})).await;
            assert_eq!(replacement.current_id().unwrap(), before);
            assert_eq!(fs::read(root.join(".ontodoc/HISTORY")).unwrap(), history);
            assert_eq!(
                fs::read_dir(root.join(".ontodoc/generations"))
                    .unwrap()
                    .count(),
                1
            );
            let response = status_json(result.unwrap());
            assert_eq!(response["fresh"], true);
            assert_eq!(
                response["generation_id"],
                App::new(&moved).current_id().unwrap()
            );
            for (path, term) in [(&root, "replacement"), (&moved, "updated")] {
                let app = App::new(path);
                let index = app.load_index().unwrap();
                assert!(index.generation.documents[0].text.contains(term));
                assert!(app.status(&index).unwrap().fresh);
            }
        }
    }

    #[tokio::test]
    async fn auto_index_builds_missing_index_then_refreshes_after_edit() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("a.md"), "# A\n\nalpha text\n").unwrap();
        let server = OntoDocServer::with_auto_index(root.path());
        let first = status_json(server.status(Parameters(StatusRequest {})).await.unwrap());
        assert_eq!(first["fresh"], true);
        assert_eq!(auto_rebuilds(&server), 1);
        // The automatic build is the CLI build: same generation id.
        let cli_id = App::new(root.path()).index().unwrap().generation_id;
        assert_eq!(first["generation_id"], cli_id.as_str());
        // A fresh index is not rebuilt; the handler reused the refresh check.
        server.status(Parameters(StatusRequest {})).await.unwrap();
        assert_eq!(auto_rebuilds(&server), 1);
        assert!(server.app.take_freshness_hint().is_none());

        std::fs::write(root.path().join("a.md"), "# A\n\nbeta text\n").unwrap();
        let request = serde_json::from_value(serde_json::json!({"query":"beta"})).unwrap();
        let found = status_json(server.search(Parameters(request)).await.unwrap());
        assert_eq!(auto_rebuilds(&server), 2);
        assert_eq!(found["fresh"], true);
        assert_ne!(found["generation_id"], first["generation_id"]);
        assert!(
            found["results"][0]["text"]
                .as_str()
                .unwrap()
                .contains("beta")
        );
    }

    #[tokio::test]
    async fn auto_index_failure_serves_stale_and_waits_before_retrying() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("a.md"), "# A\n\nalpha\n").unwrap();
        let old = App::new(root.path()).index().unwrap().generation_id;
        let server = OntoDocServer::with_auto_index(root.path());
        server.status(Parameters(StatusRequest {})).await.unwrap();
        assert_eq!(auto_rebuilds(&server), 0);

        let lock = hold_store_lock(root.path());
        std::fs::write(root.path().join("a.md"), "# A\n\nchanged\n").unwrap();
        let stale = status_json(server.status(Parameters(StatusRequest {})).await.unwrap());
        assert_eq!(auto_rebuilds(&server), 1);
        assert_eq!(stale["fresh"], false);
        assert_eq!(stale["generation_id"], old.as_str());
        // Inside the retry interval the next call does not rebuild.
        let again = status_json(server.status(Parameters(StatusRequest {})).await.unwrap());
        assert_eq!(auto_rebuilds(&server), 1);
        assert_eq!(again["fresh"], false);

        drop(lock);
        let auto = server.auto_index.as_ref().unwrap();
        *auto.last_failure.lock().unwrap() =
            std::time::Instant::now().checked_sub(RETRY_AFTER + std::time::Duration::from_secs(1));
        let fresh = status_json(server.status(Parameters(StatusRequest {})).await.unwrap());
        assert_eq!(auto_rebuilds(&server), 2);
        assert_eq!(fresh["fresh"], true);
        assert_ne!(fresh["generation_id"], old.as_str());
    }

    #[tokio::test]
    async fn auto_index_without_generation_returns_the_build_error() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("a.md"), "# A\n\nalpha\n").unwrap();
        let _lock = hold_store_lock(root.path());
        let server = OntoDocServer::with_auto_index(root.path());
        let error = server
            .status(Parameters(StatusRequest {}))
            .await
            .unwrap_err();
        assert_eq!(error.data, Some(serde_json::json!({"error":"locked"})));
        let error = server
            .status(Parameters(StatusRequest {}))
            .await
            .unwrap_err();
        assert_eq!(error.data, Some(serde_json::json!({"error":"no_index"})));
        assert_eq!(auto_rebuilds(&server), 1);
    }

    #[tokio::test]
    async fn auto_index_never_rebuilds_or_removes_an_unloadable_generation() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("a.md"), "# A\n\nalpha\n").unwrap();
        let id = App::new(root.path()).index().unwrap().generation_id;
        let meta = root
            .path()
            .join(".ontodoc/generations")
            .join(&id)
            .join("meta.json");
        std::fs::write(&meta, b"{}").unwrap();
        let server = OntoDocServer::with_auto_index(root.path());
        for _ in 0..2 {
            let error = server
                .status(Parameters(StatusRequest {}))
                .await
                .unwrap_err();
            assert_ne!(error, to_mcp(AppError::Busy));
        }
        assert_eq!(auto_rebuilds(&server), 0);
        assert_eq!(std::fs::read(&meta).unwrap(), b"{}");
    }

    #[tokio::test]
    async fn auto_index_rebuild_keeps_the_permit_and_refuses_concurrent_calls() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("a.md"), "# A\n\nalpha\n").unwrap();
        let server = OntoDocServer::with_auto_index(root.path());
        let (entered_tx, entered_rx) = tokio::sync::oneshot::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
        *server.auto_index.as_ref().unwrap().pause.lock().unwrap() = Some(Box::new(move || {
            entered_tx.send(()).unwrap();
            release_rx.recv().unwrap();
        }));
        let worker = server.clone();
        let first = tokio::spawn(async move { worker.status(Parameters(StatusRequest {})).await });
        entered_rx.await.unwrap();
        assert_eq!(server.admission.available_permits(), 0);
        assert_eq!(
            server
                .status(Parameters(StatusRequest {}))
                .await
                .unwrap_err(),
            to_mcp(AppError::Busy)
        );
        release_tx.send(()).unwrap();
        let built = status_json(first.await.unwrap().unwrap());
        assert_eq!(built["fresh"], true);
        assert_eq!(auto_rebuilds(&server), 1);
    }

    #[tokio::test]
    async fn auto_index_is_stdio_only_and_named_in_instructions() {
        let share = tempfile::tempdir().unwrap();
        std::fs::create_dir(share.path().join("a")).unwrap();
        let registry = Registry::discover_with(share.path(), 2, None).unwrap();
        assert!(registry.get("a").unwrap().auto_index.is_none());
        let root = tempfile::tempdir().unwrap();
        let note = "maintains its own index store";
        let plain = OntoDocServer::new(root.path())
            .get_info()
            .instructions
            .unwrap();
        assert!(!plain.contains(note));
        let auto = OntoDocServer::with_auto_index(root.path())
            .get_info()
            .instructions
            .unwrap();
        assert!(auto.contains(note));
        // Without the flag a missing index stays an error and nothing is built.
        let error = OntoDocServer::new(root.path())
            .status(Parameters(StatusRequest {}))
            .await
            .unwrap_err();
        assert_eq!(error.data, Some(serde_json::json!({"error":"no_index"})));
        assert!(!root.path().join(".ontodoc").exists());
    }

    #[tokio::test]
    async fn cache_reuses_shared_index_and_failed_reload_never_serves_old_data() {
        let root = tempfile::tempdir().unwrap();
        App::new(root.path()).index().unwrap();
        let server = OntoDocServer::new(root.path());
        server.status(Parameters(StatusRequest {})).await.unwrap();
        let original = server.index.lock().unwrap().as_ref().unwrap().1.clone();
        server
            .clone()
            .status(Parameters(StatusRequest {}))
            .await
            .unwrap();
        assert!(Arc::ptr_eq(
            &original,
            &server.index.lock().unwrap().as_ref().unwrap().1
        ));
        std::fs::write(root.path().join(".ontodoc/CURRENT"), "0".repeat(64)).unwrap();
        let error = server
            .status(Parameters(StatusRequest {}))
            .await
            .unwrap_err();
        assert_ne!(error, to_mcp(AppError::Busy));
        assert!(Arc::ptr_eq(
            &original,
            &server.index.lock().unwrap().as_ref().unwrap().1
        ));
        assert!(server.status(Parameters(StatusRequest {})).await.is_err());
    }

    #[tokio::test]
    async fn rejected_id_stays_closed_when_receive_is_cancelled_during_close() {
        struct PendingClose(Option<RxJsonRpcMessage<RoleServer>>);
        impl Transport<RoleServer> for PendingClose {
            type Error = std::io::Error;
            fn send(
                &mut self,
                _: TxJsonRpcMessage<RoleServer>,
            ) -> impl Future<Output = std::io::Result<()>> + Send + 'static {
                std::future::ready(Ok(()))
            }
            async fn receive(&mut self) -> Option<RxJsonRpcMessage<RoleServer>> {
                self.0.take()
            }
            async fn close(&mut self) -> std::io::Result<()> {
                std::future::pending().await
            }
        }
        let request = serde_json::from_value(serde_json::json!({
            "jsonrpc":"2.0", "id":"\u{1}".repeat(MAX_RESPONSE_BYTES), "method":"ping"
        }))
        .unwrap();
        let mut transport = BoundedTransport {
            inner: PendingClose(Some(request)),
            closed: false,
        };
        {
            let receive = transport.receive();
            let mut receive = std::pin::pin!(receive);
            std::future::poll_fn(|cx| {
                assert!(receive.as_mut().poll(cx).is_pending());
                std::task::Poll::Ready(())
            })
            .await;
        }
        assert!(transport.closed);
        assert!(transport.receive().await.is_none());
    }

    #[tokio::test]
    async fn blocking_join_failure_is_a_generic_typed_error() {
        let root = tempfile::tempdir().unwrap();
        let app = App::new(root.path());
        app.index().unwrap();
        let server = OntoDocServer::new(root.path());
        let error = server
            .blocking::<crate::cli::StatusResponse, _>(|_, _| {
                panic!("private-worker-sentinel");
            })
            .await
            .unwrap_err();
        assert_eq!(error, to_mcp(AppError::Internal));
        assert_eq!(server.admission.available_permits(), 1);
        // The tool panicked outside the cache lock, so the cache is not
        // poisoned and the next caller is served normally.
        assert!(server.status(Parameters(StatusRequest {})).await.is_ok());
        assert_eq!(server.admission.available_permits(), 1);
        assert!(
            !serde_json::to_string(&error)
                .unwrap()
                .contains("private-worker-sentinel")
        );
    }
}
