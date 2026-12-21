# Files and folders

C's `FILE` functions work on a `File` handle that `fopen` makes, and PHP's
functions read and write whole files and folders. Each throws an `Error`
with area `"file"` when the system refuses, so
`string data = file_get_contents(p);` needs no check.

A `File` buffers like C's stdio: reads and writes on one file stay in
order, and output is written out by `fflush`, `fclose`, or when the
program ends. The constants `stdin`, `stdout` and `stderr` are the
standard streams, as `File` values.

## Types

### File

```c
File   // a handle: no fields, made only by the library
```

An open file. Copies refer to the same open file, and a program cannot
look inside one. A variable of type `File` needs a value from `fopen`, as a
channel needs `chan(n)`; write `File?` for one that may be `nil`.

## Functions

| Function | Description |
| --- | --- |
| [fopen](files/fopen.md) | Open a file |
| [fclose](files/fclose.md) | Close a file |
| [fflush](files/fflush.md) | Write out a file's buffered output |
| [fprintf](files/fprintf.md) | Write formatted text to a file |
| [fputs](files/fputs.md) | Write a string to a file |
| [fputc](files/fputc.md) | Write one character to a file |
| [fscanf](files/fscanf.md) | Read formatted values from a file |
| [fgets](files/fgets.md) | Read a line from a file |
| [fgetc](files/fgetc.md) | Read one character from a file |
| [feof](files/feof.md) | Whether a read reached the end of a file |
| [remove](files/remove.md) | Delete a file or an empty folder |
| [rename](files/rename.md) | Rename or move a file or folder |
| [file_get_contents](files/file_get_contents.md) | Read a whole file |
| [file_put_contents](files/file_put_contents.md) | Write a whole file |
| [file_exists](files/file_exists.md) | Whether something exists at a path |
| [is_file](files/is_file.md) | Whether a path is a file |
| [is_dir](files/is_dir.md) | Whether a path is a folder |
| [filesize](files/filesize.md) | A file's size in bytes |
| [mkdir](files/mkdir.md) | Make a folder |
| [rmdir](files/rmdir.md) | Remove an empty folder |
| [scandir](files/scandir.md) | List a folder |
| [getcwd](files/getcwd.md) | The current folder |
| [chdir](files/chdir.md) | Change the current folder |
| [copy](files/copy.md) | Copy a file |
| [basename](files/basename.md) | The last part of a path |
| [dirname](files/dirname.md) | A path without its last part |
