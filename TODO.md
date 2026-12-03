# Notes

- Zip `layout: Pool`

    A third `ZipLayout` value (next to `Archive` and `Files`): group the files
    into N deterministic archives ("pools") and upload only the pools whose
    content changed.

    Why: `Files` uploads only changed files but leaves one Drive object per
    file (a 691-file world took far longer on the first push than a single
    zip, ~5 files/s). `Archive` is one object but re-uploads everything.
    `Pool` sits between: a changed 3 MiB `.mca` re-uploads its pool
    (~size / N) instead of the whole world, with far fewer API calls.

    Measured on a real world (Survival_I, 691 files, 1004 MiB): `Archive` and
    `Files` both end at ~673 MiB at level 9, so pooling is not about space.

    Open points:
    - Stable file -> pool assignment, so one change dirties one pool (e.g.
      hash of the relative path modulo N). Assigning by size would shift files
      between pools on every new file.
    - Deterministic archive per pool (fixed order and mtimes) so `rclone
      --checksum` can skip untouched pools.
    - Pool hash from the member hashes already stored in the per-path manifest
      (`sync/utils/manifest.rs`).
    - How to choose N, or a target pool size.
    - Pull always downloads every pool; deletions repack their pool.
