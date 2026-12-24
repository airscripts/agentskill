# Design

## Idea

Agentskill turns evidence into rules. The site shows that as a person would on
paper: a marker highlights what matters, and a number leads to its source.

- **Wordmark:** the serif wordmark, white on near black, fills the top of the
  start page as it does in `agentskill-assets/agentskill.png`.
- **Marker:** yellow is the only color. It marks evidence, the current page, and
  a pressed or hovered control. It is not decoration.
- **Sheet:** a document is shown in the opposite of the page: black on a white
  page, white on a black one.

## Color

The roles are in `src/styles/global.css`. The browser tests measure the contrast
of all text in both themes and fail below 4.5 to 1.

| Pair                     | Light                  | Dark                   | Contrast, light and dark |
| ------------------------ | ---------------------- | ---------------------- | ------------------------ |
| `ink` on `paper`         | `#0a0a0a` on `#ffffff` | `#ffffff` on `#161616` | 19.8 and 18.1            |
| `soft` on `paper`        | `#474747` on `#ffffff` | `#c4c4c4` on `#161616` | 9.3 and 10.4             |
| `ink` on `panel`         | `#0a0a0a` on `#f1f1f1` | `#ffffff` on `#242424` | 17.5 and 15.5            |
| `line` on `paper`        | `#767676` on `#ffffff` | `#7d7d7d` on `#161616` | 4.5 and 4.4              |
| `marker-ink` on `marker` | `#0a0a0a` on `#ffdf3d` | `#0a0a0a` on `#ffdf3d` | 15.0 and 15.0            |
| `band-ink` on `band`     | `#ffffff` on `#161616` | `#ffffff` on `#161616` | 18.1 and 18.1            |
| `band-soft` on `band`    | `#c4c4c4` on `#161616` | `#c4c4c4` on `#161616` | 10.4 and 10.4            |

`hairline` only separates rows and carries no meaning. The page follows the
system. The button in the footer sets a theme that the browser remembers.

## Type

Lora for everything that is read, and Fira Mono for everything that is typed or
printed. Sizes are relative and grow with the text size of the reader. A fallback
with the measures of Lora keeps the page still while the font loads. Lines of text
stay below about 75 characters.

## Layout

One column up to 60rem, and two above: evidence beside the document, and the list
of pages beside the text. The content is at most 76rem wide. Buttons are 2.75rem
(44 pixels) high.

## Behavior

Scripts add only the buttons that copy and the button that sets the theme. Without
scripts these buttons are absent. Nothing moves, apart from a
smooth jump to an anchor, and that is off when less motion is asked for.

## Words

- Headings, buttons, and page titles in Title Case, and sentences for the rest.
- "Evidence" is what the program finds, a "document" is an `AGENTS.md`, and a
  "scope" is a folder with a document of its own.
- Only plain punctuation, which a test checks in every built file.

## Known Gaps

- The address of the site has not been chosen.
- The site has been checked in Chromium only, and not with a real screen reader.
