# Changelog

All notable changes to ReasonCraft are listed here.
A version's heading says "Unreleased" until its release is prepared; then it gets the release date (docs/release.md, release checklist).

## [Unreleased]

### Added
- A crash log: after a crash or an internal fault, `crash.log` beside the recovery folder holds technical details for a bug report, without text from your maps, file names or your user folder. The next start after a crash says where it is, or that it could not be written, and File → About has **Open log folder**. Nothing is sent.
- Page setup has the orientation **Automatic**, the new default: landscape for a map that is wider than tall, otherwise portrait. An orientation saved by an earlier version is kept.
- File → Settings lists the words of the personal dictionary, each with **Remove**.
- British spelling is right in English maps, beside American: "colour" and "organise" as well as "color" and "organize". Suggestions come from both dictionaries.
- Snippets have **Move up** and **Move down**, so their order can be changed without dragging.
- The Essay tab says above each statement what it is and how it is rated, in words. A rated line of the Outline does so in its tooltip and for screen readers.
- Text in Chinese, Japanese, Korean, Hebrew, Arabic, Thai, Devanagari and other scripts shows in a font of your computer instead of as empty boxes, on the map, in the rest of the window and in PNG, SVG and PDF exports. Nothing is downloaded. Right-to-left text is only partly supported: the words of a line still stand from left to right.

### Changed
- A map opens at a readable size: whole when it fits at 75 % or more, otherwise at 75 % with the main claim at the top, or at the bottom or left, depending on the direction. Fit and Fit selection still show everything.
- Every dialog has its buttons in one order: what confirms first, Cancel last at the right edge. The answer Enter gives is filled with the accent colour; where the other answer would lose something, that is Cancel.
- The Building panel starts closed in a window under 1100 points wide. Open it with View → Building panel; it then stays open until you close it.
- Buttons, toggles, tab close buttons and one-line fields are at least 24 points high.
- Commands that open a dialog end in "…": Open…, Save As… and Reset to defaults… now do too.
- The example maps open without hints in the Check tab.
- Items that are not part of the argument yet are called "Not connected" everywhere, as on the map, instead of "parking area".

### Fixed
- Arrows and signs such as → and ∀ show on the map instead of as empty boxes.
- When drawing the window fails while ReasonCraft runs, a message says so instead of the window just disappearing.
- Pasting a copied item where it cannot go says why in the status bar instead of doing nothing.
- Pasting a loose claim (Argdown import makes one for every further top-level statement) no longer gives a file that cannot be opened: it becomes a reason under a claim, premise or card, and a category under a category.
- A map with an internal fault is no longer saved over a good file; a message says so, and the recovery copy of such a map is repaired and restores as an unsaved copy, with a note.
- Files with an unusable image shape or box width open, also those an earlier version wrote.
- A file with two entries of the same name can be saved again after opening; only the first is kept, and a note above the status bar says that something was left out.
- An image that does not match its name in the file is no longer left out silently.
- Images that only a newer version of ReasonCraft knows about are kept when the file is saved.
- Files with a very long name can be saved.
- Closing a minimised window from the taskbar asks about unsaved changes: the window comes back and shows the question.
- Autosave goes on while the window is minimised or hidden, and a file double-clicked then opens in that window instead of a second one.
- Closing the window asks about a tab that was edited while another tab was being saved, and is no longer forgotten when a tab that was being saved and closed goes at the same moment.
- The window no longer closes while a map is still being saved: a dialog waits for it, as for exports, and closes by itself. After "Quit anyway" the next start offers to recover the map; without a usable recovery folder, the dialog says that the map is lost then. If the save fails, the window stays open and shows why.
- Closing the window while a file opened from another program is still being read (from a network drive that does not answer, say) shows that dialog too, so the window can be closed with "Quit anyway" instead of refusing every time.
- A damaged settings file is no longer replaced without a word: it is kept under a name ending in `.bad`, and a note above the status bar says so. One damaged setting no longer resets the others.
- The personal dictionary has a file of its own, `dictionary.txt` beside the settings, so damaged settings no longer cost its words. Words move there from the settings at the first start; an older version does not see them there. When that file cannot be written, a note above the status bar says so and the words stay in the settings and in `dictionary.backup.txt`.
- A map whose file has an unusual name or date is autosaved too.
- After a crash, a map whose recovery details are missing or damaged is offered as well, instead of staying hidden in the recovery folder.
- Autosave goes on after an internal fault while writing a copy, and a note above the status bar says that the copy failed until a later one succeeds.
- A file that changes on disk at the very moment it is opened is noticed: saving asks before replacing it.
- Restoring maps, and opening a file that is open already, no longer freeze the window when a network drive does not answer.
- On Windows, a program that connects to ReasonCraft and then hangs no longer keeps double-clicked files from opening in the running window.
- Esc while dragging a box, a card or a snippet cancels the drag instead of dropping it where the pointer is.
- Text that is too long for its field (50,000 characters in most) is cut to what fits, keeping all the text already there, before it is laid out instead of after. A note now says so for comments, citations, essay paragraphs, the replacement text of the find bar and text pasted or dropped on the map too.
- Ctrl+Z while editing a box no longer brings back text from an earlier edit of that box.
- Dragging no longer copies the whole map every frame to check where the item may go.
- Large maps draw faster: with elbow connectors, with numbers, with the minimap, with many long links, and when zoomed out so far that the text does not show.
- Editing a map of more than 20,000 texts no longer measures all of them again after every change.
- Exporting to Argdown no longer takes seconds when thousands of boxes have the same text.
- An image that several boxes show is stored once in an SVG file, not once for each box. An export whose images take more than 512 MiB together is refused with a clear message.
- A PNG that would be too large is refused before the drawing is made.
- Copy as image no longer keeps the clipboard busy while it draws, which froze the window on Paste.
- When two exports go to the same file, or two copies to the clipboard, the one asked for last wins, also when it is ready first.
- An export to a drive that does not answer no longer holds up exports to other files, and "Quit anyway" waits for it a second at most.
- Lines deeper than 15 levels in a Word outline no longer run off the page.
- The message for a PDF with too many pages is fully translated and says what to do.
- Text with old-style line endings (a lone carriage return) no longer starts headings or lists by accident in Markdown exports.
- Grouping maps nested more than 64 levels deep can be imported again after an export to Argdown. For a map that is too large to import again (over 5,000 boxes or 2 MB), the export says so.
- Changing the language of a document starts an open spelling check again in the new language.
- A file whose language names a region, such as `nl-NL`, is spellchecked in that language instead of not at all.
- An accent written as a character of its own, or a soft hyphen, no longer splits a word for the spelling check, and replacing the word replaces all of it. Finding whole words treats them the same way.
- Words in other scripts than Latin and web addresses without `www.`, such as `example.com`, are no longer marked as misspelled.
- Notes about the safety of your work, such as autosave that cannot run or a map that was cut as it opened, stand above the status bar until you dismiss them. A note that does not fit in the status bar shows its full text in a tooltip.
- Ctrl+F and Ctrl+H on an open find bar select the old query, so typing replaces it.
- Undo and redo work while a button or a list row has the focus.
- Screen readers announce only real switches as toggles; tabs, list rows and choices have their own roles. The margin and page-scale fields have full names.
- An invalid link of a snippet stays in its field, with the hint, until it is corrected.
- The Check tab no longer says that all is well when checks are turned off or hints are ignored; it says what was left out. An ignored hint that no longer applies does not count.
- The status bar and the Check tab say "hints" everywhere, as the help does, instead of "issues" and "problems".
- The help says which page F1 opens, and Evaluate → Clear → Map has one tooltip instead of two.
- In Dutch, the dictionary is called "woordenboek" everywhere.
- The text of selected choices and toggles is easier to read in both themes; choices and toggles that are off have an edge, and text and number fields in the light theme are white.
- The + button stands beside the selected box instead of over its text.
- In a small window the edge of a side panel no longer runs through the status bar, and the export and page setup dialogs and long messages scroll so that their buttons stay in view.

### Security
- Mail links with an escaped line break or other control character in the address or a header are refused.

### Other
- Linux packages (tar.gz, deb, rpm, AppImage) are reproducible: packaging the same binary again from the same commit gives the same files. Their build date is the commit's.
- `serde` 1.0.230 and `pin-project-lite` 0.2.19 replace versions their authors withdrew; such a version now fails the dependency check, which also runs every week.
- ReasonCraft is also tested with Rust's GNU toolchain on Windows, for those who build it themselves.
- File → About → Licences names the Rust crates without their versions, which are in `Cargo.lock`.

## [0.2.1] — 2026-12-21

### Changed
- The repository moved to `Extreme-Hunt/ReasonCraft`, and the app ID follows it: `io.github.Extreme_Hunt.ReasonCraft` (Flatpak, desktop entry, window class, settings folder), `io.github.Extreme-Hunt.ReasonCraft` on macOS.
  Settings, recent files and the personal dictionary are kept under the app ID, so after the first 0.2.0 files (of 2026-11-29) 0.2.1 starts with fresh ones; recovery files are not affected.
  The MSI, deb, rpm and macOS app replace 0.2.0; the Flatpak installs as a new app beside a first 0.2.0 one, which can then be uninstalled.
  The 0.2.0 files that replaced those on 2026-12-21 have the new app ID already: 0.2.1 keeps their settings and updates their Flatpak.

### Security
- `serde_json` 1.0.157 (RUSTSEC-2026-0649, RUSTSEC-2026-0650, RUSTSEC-2026-0659).

## [0.2.0] — 2026-11-29

On 2026-12-21, after the repository moved, this release's tag was moved to a commit with the new app ID, copyright line and URLs, and files built from that commit replaced the first ones. Their checksums differ from those of the first files, and they have no build provenance, so `gh attestation verify` fails for them; `SHA256SUMS.txt` beside them is current.

### Changed
- Files open in the background: Open, Recent, the command line and files handed over by a double-click read without freezing the window, with "Opening…" in the status bar; a file already open, or restored after a crash, is only brought to the front.
- Closing the window while a file is being handed to it (a double-click in Explorer at that moment) keeps the window open and opens the file, and the status bar says why, instead of dropping it.
- Screen readers see every box and card of the map, not only those on screen; moving a screen reader's focus to an item selects it and scrolls it into view.
- Numbers are written with the separators of the interface language (1,234 in English, 1.234 in Dutch); line and version numbers stay plain.
- Large maps redraw faster: the map is laid out once per change instead of every frame, and deleting a very large branch takes a fraction of a second.

### Fixed
- At 200 % interface size the About page no longer runs past the window, and the Snippets tab's empty-state text is no longer cut off.
- Recent shows network paths as `\\server\share\…`, without the `\\?\UNC\` prefix.
- A `REASONCRAFT_PROFILE_DIR` that is not an absolute path is now reported in the status bar too, not only on the console.

### Other
- `chrono` replaced by `jiff` for timestamps (file timestamps and recovery files keep their format).
- The licence list on the About page includes the NOTICE files of the libraries that ship one, and names svg2pdf's MPL-2.0 parts; the OFL text no shipped font uses is gone.
- More release checks run in CI: each MSI is installed, run and uninstalled (x64, x86, arm64), its licence and finish pages are checked, LibreOffice opens the Word exports, the Linux build starts on Wayland, and the interface is checked at 200 % in both languages.

## [0.1.0] — 2026-11-08

The first release.

On 2026-12-21, after the repository moved, this release's tag was moved to a commit with the new app ID, copyright line and URLs, and files built from that commit replaced the first ones. Their checksums differ from those of the first files, and they have no build provenance, so `gh attestation verify` fails for them; `SHA256SUMS.txt` beside them is current.

### Building maps
- Claims, reasons, objections, rebuttals and co-premises, added from the keyboard (Tab, Shift+Tab, Ctrl+Enter) or the ribbon; reasons and objections against a whole card.
- Grouping maps with categories, and notes under any box.
- A parking area for items not connected yet, with **Connect to…** and drag and drop.
- Reordering by dragging or with Alt+arrows; changing a reason into an objection and back.
- Seventeen source types with their own icons, links on boxes, and images in boxes (prepared in the background).
- The Building panel: boxes, sources, comment presets and templates to click or drag onto the map.
- Undo and redo for every change.

### Evaluating
- Accept, doubt or reject claims and premises; rate cards strong, weak or nil, and sources solid, shaky or nil.
- Ratings tint boxes, colour borders, label cards and weight connectors; markers and shading can be turned off.
- Comments on any box, with twelve presets.
- The Check tab: hints from the course rules (missing key words, two statements in one, questions, unsupported premises, partly rated maps, ratings that disagree, parked items), each of which can be ignored or turned off.

### Layout and view
- Automatic compact layout, top-down, bottom-up or left to right.
- Curved, elbow or tapered connectors; arrowheads kept apart where many connectors meet a box.
- Minimap, outline numbers on the map, zoom to fit the map or the selection.
- Light and dark themes, and an interface size from 80 % to 200 %.
- Small windows: ribbon groups shrink from the right (labels first, then folded into drop-downs, as in WordCraft); only when that is not enough does the row scroll, with thin ‹ › arrows over its ends or the mouse wheel. The side panels give way so the map keeps room.

### Writing
- The Text panel: the Outline, the Essay (a text field for each part, ordered strongest first), the Check hints, Snippets of source text and the Help.
- Snippets dragged onto the map become reasons with their source.
- Find and replace in all box text; spellcheck in English and Dutch while typing and with F7, with a personal dictionary.

### Files and output
- `.rcraft` files (a zip with the map, the essay, the snippets and the images); files from newer versions keep the parts this version does not know.
- Autosave to a recovery folder and recovery after a crash.
- `REASONCRAFT_PROFILE_DIR` keeps the settings and the recovery folder in one folder of your choice (portable use, testing).
- One window per user: a map opened while ReasonCraft runs opens in a tab of the running window.
- Export as PNG, SVG or PDF (with page setup and print), copy as image, the outline and the essay as Markdown, plain text or Word, and Argdown export and import.
- Recent files, two example maps and four templates (Blank reasoning map, Blank grouping map, Essay plan, Peer review).

### Languages
- The interface in English and Dutch, following the computer's language until you choose; it switches at once.
- Each map has its own language, which decides the labels on the map, the linking words, the spelling dictionary, the checks and the exports.

### Help and accessibility
- Offline help in English and Dutch (17 topics), with F1 for the topic of the part you are in, and an About page with the licences.
- Every control has a name for screen readers; F6 and Shift+F6 move between the panes; the keyboard reaches every field.
- Search commands (Alt+Q) finds any command by name.
- Keyboard shortcuts for Windows and Linux, and macOS keys of their own (Cmd for Ctrl, Option for Alt).
- **Reset to defaults** in File → Settings, keeping recent files and the personal dictionary.

### Installing
- A Windows MSI for x64, x86 and arm64: for the current user by default (no administrator rights) or for everyone on the computer, with a Start menu shortcut and the `.rcraft` file association; and a portable zip.
- Linux packages for x86_64 and aarch64: `.deb`, `.rpm`, AppImage (with delta updates), Flatpak and a `.tar.gz`, with the `.rcraft` file type.
- A macOS universal app on a `.dmg` (built in CI, not yet checked on a Mac).
- `SHA256SUMS.txt` and build provenance (`gh attestation verify`) with every release, and `reasoncraft --version`.
- The app starts on machines without a usable GPU (software rendering, then OpenGL) and shows an error dialog if no renderer works.

[0.2.1]: https://github.com/Extreme-Hunt/ReasonCraft/releases/tag/v0.2.1
[0.2.0]: https://github.com/Extreme-Hunt/ReasonCraft/releases/tag/v0.2.0
[0.1.0]: https://github.com/Extreme-Hunt/ReasonCraft/releases/tag/v0.1.0
