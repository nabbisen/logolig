# User guide

How to use Logolig, in the order of its screens. The rules behind each screen are in the
[functional specification](./functional-spec.md); what the files you get contain is in the
[export specification](./export-spec.md). Installing is in the [README](/README.md).

Logolig has three pages, reached from the navigation at the side (at the bottom on a narrow window):
**Home**, **Customize** and **Settings**.

## Home: choose a picture

Give Logolig one PNG, SVG, WebP or JPEG:

- click anywhere in the bordered card (or press **Ctrl+O**) to open the file chooser, or
- drop the file onto the window. **A drop works only where your system delivers file drops**: on some
  systems (for example some Wayland setups) it does nothing, and the click always works.

Logolig goes by what a file contains, not by its name: a JPEG named `logo.png` is used as a JPEG, and a
notice says so. A very large file is not loaded and a message says what to do; the limits are in the
[specification](./functional-spec.md#input-limits). A JPEG cannot store transparency, so Logolig shows a
short notice suggesting a PNG with the background cut out, which lets a favicon adapt to light and dark
tabs.

The conversion starts at once and ends on the **Result** screen. Nothing leaves your computer.

While Logolig reads a file the **Converting** screen shows the file's name and a **Cancel** button (or press
Esc): it stops the work and brings back what you had on screen before. A drawing in an **SVG** is drawn in a
separate process that Logolig stops by itself after **30 seconds**, and, on Linux, when it holds more than
**1 GiB** of memory; a drawing that asks for more says "This SVG is too complex to convert" and nothing
else changes. **On Windows only the 30-second limit and Cancel apply**; there is no memory limit there yet.
Options you change while a file is loading apply from the next file (the preview's resize algorithm is the
exception: the preview follows it at once).

## Result: look, then save

Each file Logolig made is a card with a picture or a document mark, its size and a **Save** button.

- **Preview** (below the cards) shows the icon as it looks in a browser tab, on a phone's home screen, or
  over a checkerboard that makes transparent areas easy to see.
- **Save** one card, or **Download all (ZIP)** (Ctrl+S) for the whole set. Nothing is written to disk until
  you choose where.
- **`favicon-snippet.html`** holds the lines to paste into your page's `<head>`
  ([what it contains](./export-spec.md#html-snippet)).
- **← Back** (or Esc) returns to Home. The last result stays in memory for the session: reopen it from the
  **Last conversion** card on Home with **View results →**, without converting again.

If the picture is fully opaque, or empty, Logolig says so once, because that is a common favicon mistake
([both warnings](./functional-spec.md#transparency-warnings)).

## Customize: what to make

**Customize** chooses the output: the PNG sizes (and a size of your own), how a PNG, WebP or JPEG is turned
into SVG (three presets), whether transparent areas are kept, and, under the collapsible **Advanced
settings**, the Apple touch icon, the HTML snippet, the web manifest, grayscale copies, how the picture is
resized, and the Microsoft app logos. Every change is saved at once;
**Reset to defaults** is at the bottom. What each file contains: [export specification](./export-spec.md).

## Settings: language, theme, size

- **Language:** System, English or Japanese (日本語). The default follows your system's language; if that
  language is not supported yet, English is used, without a message.
- **Theme:** Light, Dark or **System**. System follows your operating system's light or dark setting while
  Logolig runs (on Linux through the desktop portal). Where nothing reports a theme it uses Light, and the
  Settings page says so. ([details](./functional-spec.md#theme))
- **Interface size:** see the next section.

Logolig keeps these choices, and your Customize choices, in one plain file: where it is, how to reset it
and what happens if it is damaged are in the [specification](./functional-spec.md#13-persisted-settings).

### Interface size and display scaling

To make everything larger, choose **Interface size** in **Settings**: **Normal**, **Large** (125 %) or
**Extra large** (150 %). Text, icons and spacing grow together, the choice is saved, and the window keeps a
minimum size so that nothing is cut off. Your operating system's own display scaling still works too:
checked on a native Wayland session (an output scale of 1.2 made the window 1.2 times larger); under X11
(including XWayland) the application was **not** scaled by the system in that check, so there the Interface
size setting is the way to enlarge it. Windows and macOS were not checked.

## Keyboard

Everything can be done without the mouse. **Tab** and **Shift+Tab** move through the controls, **Enter** and
**Space** press a button or toggle a checkbox, and the arrow keys choose within a group of choices.
**F1** shows the list of shortcuts (Ctrl+O choose a file, Ctrl+S download all, Esc close the message or go
back, Ctrl+1 / 2 / 3 Home, Customize, Settings; Cmd replaces Ctrl on macOS). The full description is in
[`ui-a11y.md`](./ui-a11y.md#keyboard-support). **Screen readers are not supported yet.**

## Good to know

- Logolig never uploads anything and uses no network; it works on your computer only.
- Windows and macOS: not run by a person yet (see the [README](/README.md#install)).
- A state is never shown by colour alone (a ticked box, a dot in a ring, a filled item): see
  [`ui-a11y.md`](./ui-a11y.md#status-not-just-color).
