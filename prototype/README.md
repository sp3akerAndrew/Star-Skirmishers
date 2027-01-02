# Sullivan's prototype

`Star_Skirmishers.html` is the newest version of the game as Sullivan makes it: one file that opens in a browser. It shows how the game should look and play. We build its changes into our own versions in our own way, so nothing here is part of what players get from us.

The file is stored exactly as Sullivan made it. Do not edit, format or build it. The name stays the same for every version, so that git can compare them.

| Version | Added | Notes |
| --- | --- | --- |
| 1.13 | 2026-12-30 | Calls itself "V 1.121 PLAYTEST" on screen |
| 1.131 | 2027-01-01 | Flight Academy overhaul, equipment-specific explosions, tractor vortex, combat balance and controls |

## For Sullivan

Always start from your own newest file. Anything that we add, such as online play, is not in it.

## When a new version arrives

1. Replace `Star_Skirmishers.html` with the new file, add a line to the table, and commit only that. Git keeps the older versions.
2. Compare it with the version before, and give Andrew a plain list of everything that changed, also what the announcement leaves out.
3. Build the changes our own way. Copy the look and the experience that Sullivan intends, not necessarily the logic of the file, and keep the game as fast as it can be.
4. Check the result against the file: the same computer fights, step by step, and the same screens side by side.
5. Publish only after Andrew approves.

## Comparing two versions

Pictures and sounds are inside the file as very long lines, so cut the lines. In Git Bash:

```bash
git log --oneline -- prototype/Star_Skirmishers.html
git diff <older commit> <newer commit> -- prototype/Star_Skirmishers.html | cut -c1-600
```

A line that is cut at 600 characters can still have changed after that point. Look at those by themselves.
