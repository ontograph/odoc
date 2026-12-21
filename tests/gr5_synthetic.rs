//! G15: disposable Markdown and invented section judgments only. No run loader.
use ontodoc::eval::metrics::{Qrels, condensed_ndcg_at, judged_at, ndcg_at};
use ontodoc::eval::run::{CUTOFF, System, rank_sections};
use ontodoc::eval::stats::paired_bootstrap;
use ontodoc::eval::sweep::{MissStage, attribute_miss};
use ontodoc::search::{Mode, Params, SearchIndex};
use ontodoc::store::{IndexConfig, build};
use std::fs;

#[test]
fn gr5_stages() {
    let root = tempfile::tempdir().unwrap();
    fs::write(
        root.path().join("tree.md"),
        "# Root\n\nintro\n\n## Leaf\n\ntoucan\n",
    )
    .unwrap();
    for i in 0..51 {
        fs::write(root.path().join(format!("d{i:02}.md")), "# A\n\nkiwi\n").unwrap();
    }
    let index = SearchIndex::new(build(root.path(), &IndexConfig::default()).unwrap());
    let stage = |query, id| attribute_miss(&index, query, id, System::B1);
    assert_eq!(stage("kiwi", "missing.md#a"), MissStage::NotIndexed);
    assert_eq!(stage("kiwi", "tree.md#root"), MissStage::LexicalMiss);
    // The full parent span includes its child; the parent's own chunk does not.
    assert_eq!(stage("toucan", "tree.md#root"), MissStage::ChunkBoundary);
    let deep = index.search("kiwi", &Params::new(Mode::Lexical, 51));
    assert_eq!(deep.hits.len(), 51);
    let section = |i: usize| &index.generation.chunks[deep.hits[i].chunk].section_id;
    assert_eq!(section(50), "d50.md#a");
    assert!(deep.hits[50].score > 0.0);
    // Same stage as vocabulary mismatch, despite a positive score below FETCH.
    assert_eq!(stage("kiwi", section(50)), MissStage::LexicalMiss);
    assert_eq!(stage("kiwi", section(10)), MissStage::Truncated);
    let top = rank_sections(&index, System::B1, "kiwi");
    assert_eq!(top.len(), CUTOFF);
    assert_eq!(top.last().unwrap().0, *section(9));
    // The helper assumes a miss. Calling it on a retained hit would mislead.
    let fused = rank_sections(&index, System::B3(0.0), "kiwi");
    assert!(top.iter().map(|r| &r.0).eq(fused.iter().map(|r| &r.0)));
    assert_eq!(
        attribute_miss(&index, "kiwi", section(0), System::B3(0.0)),
        MissStage::FusionDisplaced
    );
}

#[test]
fn gr5_projection() {
    let root = tempfile::tempdir().unwrap();
    let paragraph = format!("{}\n\n", "kiwi ".repeat(220));
    fs::write(
        root.path().join("a.md"),
        format!("# A\n\n{}", paragraph.repeat(12)),
    )
    .unwrap();
    fs::write(root.path().join("b.md"), "# B\n\nkiwi\n").unwrap();
    let index = SearchIndex::new(build(root.path(), &IndexConfig::default()).unwrap());
    let raw = index.search("kiwi", &Params::new(Mode::Lexical, 50));
    assert!(raw.hits.len() > CUTOFF);
    let ids: Vec<_> = raw
        .hits
        .iter()
        .map(|hit| index.generation.chunks[hit.chunk].section_id.as_str())
        .collect();
    assert!(ids[..CUTOFF].iter().all(|id| *id == "a.md#a"));
    let b = ids.iter().position(|id| *id == "b.md#b").unwrap();
    assert_eq!(
        rank_sections(&index, System::B1, "kiwi"),
        [
            ("a.md#a".into(), raw.hits[0].score),
            ("b.md#b".into(), raw.hits[b].score)
        ]
    );
}

#[test]
fn gr5_displacement() {
    // Short, complete synthetic lists. Paths are metadata, not parsed IDs.
    let paths = [("lost", "x.md"), ("new", "x.md"), ("unknown", "z.md")];
    let grades = Qrels::from([
        ("lost".into(), 2),
        ("new".into(), 1),
        ("kept".into(), 1),
        ("zero".into(), 0),
    ]);
    let b1 = ["lost", "kept", "zero"];
    let mode = ["unknown", "new", "kept"];
    let relevant = |id: &&str| grades.get(*id).is_some_and(|g| *g > 0);
    let lost: Vec<_> = b1
        .into_iter()
        .filter(|id| !mode.contains(id))
        .filter(relevant)
        .collect();
    let entrants: Vec<_> = mode.into_iter().filter(|id| !b1.contains(id)).collect();
    assert_eq!(lost, ["lost"]);
    assert_eq!(entrants, ["unknown", "new"]);
    let path = |id| paths.iter().find(|row| row.0 == id).unwrap().1;
    assert_ne!(path(entrants[0]), path(lost[0]));
    assert_eq!(path(entrants[1]), path(lost[0]));
    assert_eq!(grades.get(entrants[0]), None);
    assert_eq!(grades.get("zero"), Some(&0));
    assert_eq!(
        entrants.into_iter().filter(relevant).collect::<Vec<_>>(),
        ["new"]
    );
    // Two relevant in both, but grade 2 leaves and the retained 1 drops 2 -> 3.
    // Discounts at 1,2,3: 1, 1/log2(3), 1/2. Ideal gains are 2,1,1.
    let d = 0.630_929_753_571_457_5;
    let ideal = 2.0 + d + 0.5;
    let delta = ndcg_at(&grades, &mode, CUTOFF).unwrap() - ndcg_at(&grades, &b1, CUTOFF).unwrap();
    assert!((delta - (0.5 - 2.0) / ideal).abs() < 1e-12);
    assert_eq!(judged_at(&grades, &mode, CUTOFF), 2.0 / 3.0);
    let condensed = condensed_ndcg_at(&grades, &mode, CUTOFF).unwrap();
    assert!((condensed - (1.0 + d) / ideal).abs() < 1e-12);
    assert!(ndcg_at(&grades, &["lost", "lost"], CUTOFF).is_err());
    // Two query clusters within one corpus: a loss and its reverse. Mean 0;
    // resampling both from either query gives the two endpoints (1/4 each).
    let ci = paired_bootstrap(&[&[delta, -delta]], 10_000, 15);
    assert_eq!((ci.mean, ci.lo, ci.hi), (0.0, delta, -delta));
}
