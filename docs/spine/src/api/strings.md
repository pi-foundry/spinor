# Strings and characters

From C's `<string.h>` and `<ctype.h>`, plus seven picks from PHP. Strings
are values, so nothing changes a string in place: `strcat` and the others
return a new one. Positions count characters, not bytes, and start at 0.
The character tests and case changes know letters beyond ASCII, so `ñ` is
a letter; `isdigit` is `0` to `9` only.

## Functions

| Function | Description |
| --- | --- |
| [strlen](strings/strlen.md) | The number of characters in a string |
| [strcmp](strings/strcmp.md) | Compare two strings |
| [strncmp](strings/strncmp.md) | Compare the start of two strings |
| [strchr](strings/strchr.md) | Find the first position of a character |
| [strrchr](strings/strrchr.md) | Find the last position of a character |
| [strstr](strings/strstr.md) | Find a string inside another |
| [strcat](strings/strcat.md) | Join two strings |
| [toupper](strings/toupper.md) | Upper case for a char or a string |
| [tolower](strings/tolower.md) | Lower case for a char or a string |
| [isdigit](strings/isdigit.md) | Whether a char is a digit |
| [isalpha](strings/isalpha.md) | Whether a char is a letter |
| [isalnum](strings/isalnum.md) | Whether a char is a letter or a digit |
| [isspace](strings/isspace.md) | Whether a char is white space |
| [isupper](strings/isupper.md) | Whether a char is an upper-case letter |
| [islower](strings/islower.md) | Whether a char is a lower-case letter |
| [substr](strings/substr.md) | Part of a string |
| [str_replace](strings/str_replace.md) | Replace every occurrence of a string |
| [str_repeat](strings/str_repeat.md) | Repeat a string |
| [str_pad](strings/str_pad.md) | Pad a string to a width |
| [trim](strings/trim.md) | Remove white space at both ends |
| [explode](strings/explode.md) | Split a string into a list |
| [implode](strings/implode.md) | Join a list of strings |
