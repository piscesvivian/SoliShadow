# SoliShadow

SoliShadow is a desktop application for Windows that finds duplicate and near-duplicate files on local drives, so a photo library can be cleaned up without opening a single folder. Results stay on the machine: nothing is uploaded, no account is required.

## The problem it solves

Photo libraries accumulate copies. A picture is saved twice from a chat app, re-exported from an editor, backed up from a phone, then edited again under a new name. The files differ in size, name, folder and timestamp, but the content is the same. Comparing them by hand is slow and risky, because it is hard to tell which copy is the original.

## How a cleanup works

1. **Choose scan locations.** Folders and drives are added as scan locations, with a minimum file size so icons and thumbnails do not flood the results. Each location shows whether the index already covers it and what the drive is expected to read at.
2. **Watch the scan.** The progress page reports each stage on its own timetable: enumeration, prefix hashing, full hashing, and the optional byte check. Throughput, bytes read, skipped files and read errors are counted as they happen, with a live feed of the files being compared.
3. **Review groups.** Every duplicate set is shown as a group with one copy marked Kept and the rest marked Delete. The preview panel shows the evidence behind the match: size, the prefix window, the full hash, resolution, modification time, and the rule that decided which copy stays.
4. **Apply the result.** Files go to the Recycle Bin rather than being erased outright, and every removal is written to a deletion log.

## Deciding which copy to keep

A group is resolved by a rule set with a fixed priority, listed above the groups, and the first rule that separates two files decides. Rules can be switched on or off one at a time; the order itself does not change, and the whole set applies to every group at once.

- A copy without a "copy" marker, such as `duplicate`, `copy` or a trailing number, wins over a marked one.
- A shorter file name wins over a longer one.
- A file inside a protected folder is never removed. It does not always win: the copy marker and the shorter name are checked first.
- Higher resolution wins over lower resolution.
- An older file wins over a newer one.

Individual files can still be judged by hand, one at a time, when a group needs a closer look, and those verdicts can be undone.

The verdict is never left unexplained: the preview panel has a "Why kept" or "Why removed" row that names the rule by its number in the rule bar, says when a protected folder or a manual verdict overrode the chain, and states it plainly when all rules tie and the first copy found stays.

## Similar images, not just identical files

Besides byte-identical duplicates, SoliShadow detects visually similar shots: the same scene re-saved at a different quality, a resized version, or a burst of near-identical frames. A similarity view groups those images by how close they are, so one representative can be kept. Similarity is a browsing aid: it never marks a file for removal by itself.

## How sure a match is

The comparison level decides how much of each file is actually read, and the interface states which level produced the current results.

- **Sample** reads only the opening part of each file (8 KB by default). It is fast and finds the obvious copies, but two files that begin alike can still differ later on.
- **Full hash** re-reads every candidate in full with BLAKE3, so a group is known to be byte-identical.
- **Full + byte compare** additionally compares the bytes of the files that are about to be removed.

The application starts at Sample, so switching to Full hash or above is what turns a plausible group into a verified one. Results carry the level they were produced at, and changing the configuration marks them as stale until the next scan.

## Safe by construction

- **Deletion log.** Every removal is written to a log with the original path and the time of the action.
- **Protected folders.** Any folder can be protected; nothing inside it is offered for removal.
- **Recycle Bin.** Removed files go to the Recycle Bin, so a mistake is reversible.
- **Byte-verified pass.** The byte check can be turned on before anything is removed.

## Built for large libraries

Scanning stays responsive on hundreds of thousands of files: the index reuses full hashes when a path and its modification time are unchanged, the window keeps only the rows it draws, and thumbnails are loaded at display size. A scan can be stopped and resumed, and results appear while it is still running.

![Duplicate groups with the kept copy and the removals marked](preview0.png)

## Source

SoliShadow is developed in the open at https://github.com/piscesvivian/SoliShadow
