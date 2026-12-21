# OntoDoc 0.2.0 publication decision — 2026-12-21

After requesting publication, the owner removed two 0.2.0 publication requirements: a separately authenticated checksum receipt from an approved authority, and confirmation of a private vulnerability-reporting channel. This supersedes those clauses in the G09 record for this release only; G09 itself was an offline rehearsal and remains closed. No GitHub reporting settings change is authorized by this decision.

The [0.2.0 recipe](../docs/RELEASE_0.2.0_PLAN.md) retains clean-commit source and packaging identity, exact repack, a builder-retained receipt pin, temporary installation, five-tool smoke and rollback. Verify the uploaded files and the anonymous installer separately. Release checksums are not independent publisher authentication. No change to deployment support, evaluation, ranking or benchmark claims.

`58791b4bb7e86724123b16fb599942b8114858c2` was the previously verified 0.2.0 candidate, not the release commit for this decision. The policy edit changes the packaging inputs, so use a new package and receipt from the updated public commit. Preserve all prior evidence and packages.

## Published 0.2.0

[GitHub release v0.2.0](https://github.com/ontograph/odoc/releases/tag/v0.2.0) is Latest as of 2026-12-21 16:10:57 UTC. The tag and both receipt scopes identify `05bfda56cc54f0ab524ec49cda505a901113be68`. Archive SHA-256 `9ede4e9869a1653ac675a1c53528449d1caf048ba6926b618759c349b6767eaa`; builder-retained receipt SHA-256 `cd55590990a3d332443c533596bff46ed9b377c8e12942cd436279526470a89d`. The new build's executable is byte-identical to the earlier clean candidate; the archive and receipt changed for the new packaging inputs.

- `CARGO_BUILD_JOBS=4 cargo build --release --locked --offline` with the recipe's path remaps, both packs and exact byte comparison, and independent `verify --pin` and `verify --pin --smoke --previous` passed. Rollback used the executable from the checksum-verified public 0.1.2 archive, not the earlier local fixture. No live installation was changed.
- `python3 -B -m unittest discover -s tests -p test_candidate.py` passed in the builder (7 tests), strict `test_active_docs.py` and `test_package_licence.py` passed (6 and 2), and `sh -n install.sh` and `git diff --check` passed. The candidate tests need the build output; the first attempt in the verifier checkout lacked it. Full Rust tests and lint ran for the earlier clean candidate, not the documentation-only release delta.
- All four draft and anonymously downloaded public assets matched the verified local copies. The release installer also matched public `main`. Anonymous pinned and Latest installer paths produced the tagged executable in disposable homes; upgrade and restoration of the 0.1.2 backup, CLI smoke and all five stdio tools passed. No ingress or retrieval-quality validation was performed.
