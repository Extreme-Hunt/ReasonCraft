# Languages and spelling

ReasonCraft keeps two languages apart: the language of the **interface** (menus, buttons and this help) and the language of each **document** (the map you write).

## The interface language

View > **Language** switches the interface between English and Nederlands. **System** follows the language of your computer. The same choice is in File > Settings. The help follows the interface language.

## The document language

Each map has its own language, English or Dutch, set on the File > **Document** page. It is used for:

- the checks that look at words: "and"/"or" ("en"/"of" in Dutch) and the key words, which skip the common words of that language. See [Checks](checks);
- spellcheck;
- the linking words and source names in the outline and essay exports.

File > Settings > **Language of new documents** sets the language a new map starts with. With **Same as interface** (the default) a new map takes the language of the interface. Templates start in this language too; the example maps are in the language of the interface.

## Spelling

Misspelled words get a red underline while you type in a box, an essay paragraph, a snippet or a comment. The dictionaries for English (American and British) and Dutch come with ReasonCraft, so this works offline. Underlines never show on the map or in exports.

- **F7** (or Home > **Spelling**) goes through the misspellings in box text, sources and notes, one at a time, from the selection.
- For each word you can pick a suggestion and use **Change** or **Change all**, skip it with **Ignore** or **Ignore all**, or **Add to dictionary**.
- The personal dictionary is kept in a file of its own beside your settings and counts for every language. File > Settings lists its words, each with **Remove**; with many words, **Find a word** shortens the list.
- In an English map both American and British spelling are right: "color" and "colour", "organize" and "organise". Suggestions come from both. ReasonCraft does not check that a map keeps to one of them.
- Words in other scripts than Latin, web and mail addresses, words with digits and short words in capitals are not checked.
- When you change the language of the document, a spelling check that is open starts again in the new language.
- File > Settings turns spellcheck off.

## Other scripts

You can write in any language. For scripts that ReasonCraft has no letters for, such as Chinese, Japanese, Korean, Hebrew, Arabic, Thai and Devanagari, it looks for a font on your computer the first time it meets them. Until the font is there, a moment later, you see empty boxes. PNG, SVG and PDF exports use the same fonts as the map. Nothing is downloaded: without a suitable font the boxes stay.

- **Hebrew, Arabic and other scripts written from right to left are only partly supported.** The letters of a word stand in the right order and Arabic letters join, but the words of a line stand from left to right. A line of more than one word is therefore in the wrong order, on the map and in PNG, SVG and PDF exports.
- Chinese, Japanese and Korean share many characters that each language draws a little differently. The first text you use decides: with Japanese kana in it a Japanese font comes first, with Korean hangul a Korean one, otherwise a Chinese one. The choice holds until you close ReasonCraft.
- Accents that the font of a letter lacks, such as stress marks in Russian, are missing on the map but do show in PNG, SVG and PDF exports.
- A font whose licence does not allow it in a PDF is not used on the map either.

## Theme and size

View > Theme picks System, Light or Dark; the button in the status bar switches between light and dark. File > Settings > **Interface size** makes the whole interface larger or smaller (80 % to 200 %), apart from the zoom of the map.

## Read on

- [Files and recovery](files-and-recovery)
- [Keyboard shortcuts](keyboard)
