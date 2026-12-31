# Make a pet

A pet is a text file ending in `.pet`. Here is a complete one:

```
name: Blobby
author: your name
speed: 3

k = #222222
b = #66ccff

[idle]
.kkkk.
kbbbbk
kbkbkk
kbbbbk
.kkkk.
---
......
.kkkk.
kbkbkk
kbbbbk
.kkkk.
```

- **Colors:** pick any character and give it a color. `.` is always see-through.
- **Pictures:** each character is one pixel. `---` starts the next picture of the animation.
- **Direction:** draw your pet facing **right**. It is flipped when it walks left.
- **Feet:** the bottom row is what touches the ground.
- **Size:** every picture must be the same size, up to 32x32. Around 16x13 looks right next to
  the others.
- **Speed:** from 1 (slow) to 10 (fast). You can leave it out.
- Lines starting with `//` are notes.

## Animations

Only `[idle]` is required. Anything you leave out uses the idle pictures.

| Section | When |
| --- | --- |
| `[idle]` | Standing around |
| `[walk]` | Walking |
| `[sleep]` | Napping |
| `[fall]` | Falling or thrown |
| `[held]` | Being carried by the mouse |
| `[happy]` | Being cuddled |

Idle pictures last 0.6 seconds each, sleep 0.9 and the rest 0.16. To make a picture last longer,
repeat it. The cat blinks by having four open-eyed pictures and one closed.

## Try it

1. Right-click any pet and choose **Open my pets folder**.
2. Put your file there.
3. Right-click again and choose **Reload pets**. Your pet is now in the menu.

If something is wrong, a message tells you which line to look at.

## Share it

You can do all of this on the GitHub website:

1. Open the [`pets`](../pets) folder, then choose **Add file** and **Create new file**.
2. Name it something like `blobby.pet` and paste your pet in.
3. Choose **Commit changes** and follow the steps to open a pull request.

Only share art you made yourself or have the right to share. That rules out characters from games,
films and shows.
