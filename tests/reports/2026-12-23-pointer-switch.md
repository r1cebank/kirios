# Pointer keeps the previous experience's colour

Run: December 23, 2026. Status: **fixed**; passed in the x86_64 test VMs.
Follows the open problem in
[M3-04](2026-12-23-m3-04-encrypted-secrets.md) and the pointer section of the
[desktop experience report](2026-11-16-desktop-experience.md).

## Cause

Hyprland 0.55.4 (`a0136d8c`) with libwayland 1.25.0, read from source:

- `hyprctl setcursor` loads the theme but does not redraw the pointer, and
  `setCursorFromName` ignores a name equal to the last one.
- Showing a hidden pointer does redraw it. Hyprland acts on `cursor:invisible`
  only in `ensureCursorRenderingMode`, which here runs on a 500 ms timer.
- The shell started its 700 ms when it launched `hyprctl`, not when Hyprland
  handled the request. If Hyprland answers late, "hide" and "show" are handled
  with no timer run between them, and the old pointer stays.
- Classic's `hyprctl reload` also resets `cursor:invisible`. It ran as a
  separate process, ordered only by a 150 ms delay.

This mechanism is confirmed: with the compositor stopped for 2 or 7 seconds
during a switch, its debug log had no "Hiding the cursor" line and the pointer
stayed teal, every time. Classic was affected as well as Quiet.

**Not confirmed:** that a late compositor caused the failure in job `aa21ea96…`.
That run kept no compositor log. The symptom is the same.

CPU load alone, up to 60 busy processes on 4 virtual CPUs, did not reproduce it.

## Change

`shell.qml` sends its compositor requests one at a time, each after Hyprland
answered the one before: layout or reload, then hide, then show. The hidden time
(600 ms) starts when the hide is answered. The timer is due within 500 ms of
that, and libwayland runs due timers before it reads new requests, so the show
always comes after the pointer was seen hidden. A slow machine makes the pointer
stay hidden longer instead of keeping the wrong one.

`hyprctl` gives up after five seconds without an answer. The shell then repeats
the request, once a second, until it is answered.

A fixed wait remains because this Hyprland has no request that redraws the
pointer directly.

## Tested

Switches with the correct pointer afterwards, read from the framebuffer
(job `0b8959bcc9f7450086bf62496bda24a7`, both shells in the same run):

| Condition | Old shell | New shell |
|---|---|---|
| No stall, including rapid switches | 17 of 17 | 17 of 17 |
| Stalled, to Quiet or classic | 0 of 8 | 8 of 8 |
| Stalled, to Studio | 4 of 4 (pointer had never changed) | 4 of 4 |
| 60 busy processes | 12 of 12 | 12 of 12 |

`desktop-experience-vm` now makes six switches among classic, Quiet and Studio
with the compositor stopped for two seconds, and checks the exact pointer colour
and that the pointer is shown again. The existing pointer checks are unchanged.

Job `24bac454cc3f48319518a93f2873c209`, snapshot `b0c95da61f75…`, exit 0:
`format`, `desktop-experience-vm`, `desktop-shell-vm`, `desktop-preferences-vm`
and `desktop-welcome-vm`, started together. In the same job the new test failed
against the old shell, as it should, at the first stalled switch.

That job's own summary lines say `FAIL` for each check. They are wrong: the job
wrote its log into the source folder, which changed the source hash, so the
summary looked for builds that did not exist. The build's exit status and each
test's log show the passes. Only documents changed after that snapshot.

## Limits

- A configuration reload from elsewhere while the pointer is hidden can still
  cancel the hide, and the old pointer then stays until the next switch.
- If the shell dies while the pointer is hidden, it stays hidden until the
  restarted shell refreshes it, as before.
- Not tested: physical hardware, ARM64 and more than one display.
