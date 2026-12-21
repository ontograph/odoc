# OntoDoc 0.2.0 publication decision — 2026-12-21

After requesting publication, the owner removed two 0.2.0 publication requirements: a separately authenticated checksum receipt from an approved authority, and confirmation of a private vulnerability-reporting channel. This supersedes those clauses in the G09 record for this release only; G09 itself was an offline rehearsal and remains closed. No GitHub reporting settings change is authorized by this decision.

The [0.2.0 recipe](../docs/RELEASE_0.2.0_PLAN.md) retains clean-commit source and packaging identity, exact repack, a builder-retained receipt pin, temporary installation, five-tool smoke and rollback. Verify the uploaded files and the anonymous installer separately. Release checksums are not independent publisher authentication. No change to deployment support, evaluation, ranking or benchmark claims.

`58791b4bb7e86724123b16fb599942b8114858c2` was the previously verified 0.2.0 candidate, not the release commit for this decision. The policy edit changes the packaging inputs, so use a new package and receipt from the updated public commit. Preserve all prior evidence and packages.
