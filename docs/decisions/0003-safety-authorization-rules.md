# 0003. Safety authorization rules

- Status: accepted
- Date: 2026-11-16

## Context

PLAN.md section 4 lists the rules every deletion must pass. Some points needed interpretation.

## Decisions

1. **Single door.** `safety::Authorizer::authorize(path, ctx)` returns an `AuthorizedPath` with
   no public constructor. The only deletion functions (`delete_permanently`, `delete_empty_dir`,
   `move_to_recycle_bin`) live in `safety.rs` and accept nothing else. They check again for a
   reparse point right before deleting, in case the item was swapped after authorization.
2. **Category scope.** In category context, the target must be strictly inside one of the
   category's resolved catalog paths (`Contents` mode) or be one of them (`Files` mode). Because
   browser categories only list cache folders, this is what limits browser cleaning to cache
   subfolders. Anything else under a browser `User Data`/`Profiles` folder is denied.
3. **Exceptions are narrow.** The Large files, Duplicates and `node_modules` contexts may
   reach user content folders (Documents, Desktop, Pictures, Videos, Music, OneDrive*, including
   redirected known folders). They never reach secrets (`.ssh`, `.gnupg`, `.aws`, `.azure`,
   `.kube`, Windows Credentials and Protect), LimpaWin's own folders, browser profiles or other
   users' folders. The plan lists only Large files and `node_modules`; Duplicates gets the same
   rule as Large files because it also deletes individual, user-picked files that go to the
   Recycle Bin by default.
4. **Path shape first.** UNC, `\\?\UNC\` and device paths are refused before any file system
   call, so a scan never reaches out to the network. Paths with `.` or `..` are refused instead
   of normalized.
5. **Reparse points.** Every ancestor of the raw path is checked before canonicalization
   (canonicalizing would silently resolve a junction), and the canonical path is checked again.
6. **Containment.** A folder that contains an allowed root or a protected folder is refused
   (for example `%USERPROFILE%\AppData`), in addition to refusing the roots themselves.
7. **Not in `authorize`.** The 24 h age filter for temp files and the open-app rules are the
   cleaner's job, since they depend on the category and are not about whether a path may ever be
   deleted.

## Consequences

- A category can never delete outside its own catalog paths, even if the UI sends a wrong path.
- The symlink case of the test suite is skipped on machines without symlink rights (no Developer
  Mode or admin rights). Junctions exercise the same reparse-point check, and CI runners have
  admin rights.
