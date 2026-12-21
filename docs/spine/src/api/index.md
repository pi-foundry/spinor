# API reference

Every function Spine gives a program, one page each, in the style of the [PHP manual](https://www.php.net/manual/en/funcref.php): a description, the signature, the parameters, what it returns, what it throws, examples and related functions. Every function is always in scope; there is nothing to import.

The pages are generated from the library itself, and every example on them is run by the test suite, so the output shown is the output you get.

A failing function throws the built-in `Error` struct (see [Built-ins](builtins.md)), whose `area` names the part of the library.

## By area

| Area | Functions |
| --- | --- |
| [Built-ins](builtins.md) | 9 |
| [Input and output](stdio.md) | 7 |
| [Strings and characters](strings.md) | 22 |
| [System and time](system.md) | 18 |
| [Collections](collections.md) | 24 |
| [Sync](sync.md) | 7 |
| [Files and folders](files.md) | 26 |
| [Math](math.md) | 18 |
| [Statistics](stats.md) | 7 |
| [Time zones and RFC 3339](time.md) | 10 |
| [URLs, base64 and hashes](encoding.md) | 10 |
| [Running programs](process.md) | 2 |
| [TCP](tcp.md) | 7 |
| [HTTP](http.md) | 19 |
| [WebSockets](websockets.md) | 7 |
| [JSON](json.md) | 4 |
| [Templates](templates.md) | 3 |
| [Logging](logging.md) | 6 |

## A to Z


### A

- [abort](system/abort.md) — End the program at once
- [abs](system/abs.md) — Absolute value of an int
- [acos](math/acos.md) — Arccosine
- [all](collections/all.md) — Whether a test holds for every element
- [any](collections/any.md) — Whether a test holds for some element
- [append](builtins/append.md) — A list or set with one more element
- [argc](system/argc.md) — How many command-line arguments there are
- [argv](system/argv.md) — The command-line arguments
- [asin](math/asin.md) — Arcsine
- [atan](math/atan.md) — Arctangent
- [atan2](math/atan2.md) — Arctangent of y/x, by quadrant
- [atof](system/atof.md) — Read the float at the start of a string
- [atoi](system/atoi.md) — Read the integer at the start of a string

### B

- [base64_decode](encoding/base64_decode.md) — Decode base64 into text
- [base64_decode_bytes](encoding/base64_decode_bytes.md) — Decode base64 into binary data
- [base64_encode](encoding/base64_encode.md) — Encode text as base64
- [base64_encode_bytes](encoding/base64_encode_bytes.md) — Encode binary data as base64
- [basename](files/basename.md) — The last part of a path

### C

- [ceil](math/ceil.md) — Round up
- [chan](builtins/chan.md) — Make a channel
- [chdir](files/chdir.md) — Change the current folder
- [clock](system/clock.md) — Processor time used
- [close](builtins/close.md) — Close a channel
- [copy](files/copy.md) — Copy a file
- [cos](math/cos.md) — Cosine
- [count](collections/count.md) — How many times an element appears

### D

- [delete](builtins/delete.md) — Remove a dict key, a set element or a list element
- [difftime](system/difftime.md) — Seconds between two times
- [dirname](files/dirname.md) — A path without its last part
- [div](system/div.md) — Quotient and remainder together
- [duration_text](time/duration_text.md) — A length of time as short text

### E

- [exit](system/exit.md) — End the program with an exit code
- [exp](math/exp.md) — e raised to a power
- [explode](strings/explode.md) — Split a string into a list

### F

- [fabs](math/fabs.md) — Absolute value of a float
- [fclose](files/fclose.md) — Close a file
- [feof](files/feof.md) — Whether a read reached the end of a file
- [fflush](files/fflush.md) — Write out a file's buffered output
- [fgetc](files/fgetc.md) — Read one character from a file
- [fgets](files/fgets.md) — Read a line from a file
- [file_exists](files/file_exists.md) — Whether something exists at a path
- [file_get_contents](files/file_get_contents.md) — Read a whole file
- [file_put_contents](files/file_put_contents.md) — Write a whole file
- [filesize](files/filesize.md) — A file's size in bytes
- [filter](collections/filter.md) — The elements a test keeps
- [floor](math/floor.md) — Round down
- [fmod](math/fmod.md) — Remainder of a division of floats
- [fopen](files/fopen.md) — Open a file
- [fprintf](files/fprintf.md) — Write formatted text to a file
- [fputc](files/fputc.md) — Write one character to a file
- [fputs](files/fputs.md) — Write a string to a file
- [fscanf](files/fscanf.md) — Read formatted values from a file

### G

- [gcd](stats/gcd.md) — Greatest common divisor
- [get](collections/get.md) — A dict value, or a default
- [getchar](stdio/getchar.md) — Read one character
- [getcwd](files/getcwd.md) — The current folder
- [getenv](system/getenv.md) — Read an environment variable

### H

- [has](builtins/has.md) — Whether a collection holds a value
- [http_address](http/http_address.md) — Where a server listens
- [http_get](http/http_get.md) — Fetch a URL
- [http_limits](http/http_limits.md) — Limit body size and answer time
- [http_listen](http/http_listen.md) — Start a server that takes every request
- [http_post](http/http_post.md) — Post a body to a URL
- [http_request](http/http_request.md) — Send any HTTP request
- [http_route](http/http_route.md) — Send matching requests to the program
- [http_server](http/http_server.md) — Make a web server to set up
- [http_start](http/http_start.md) — Start listening
- [http_static](http/http_static.md) — Serve a folder of files
- [http_stop](http/http_stop.md) — Stop a server
- [http_tls](http/http_tls.md) — Serve HTTPS
- [hypot](math/hypot.md) — Length of a right triangle's longest side

### I

- [implode](strings/implode.md) — Join a list of strings
- [index_of](collections/index_of.md) — The position of an element
- [insert](collections/insert.md) — Put an element at a position, in place
- [is_dir](files/is_dir.md) — Whether a path is a folder
- [is_file](files/is_file.md) — Whether a path is a file
- [isalnum](strings/isalnum.md) — Whether a char is a letter or a digit
- [isalpha](strings/isalpha.md) — Whether a char is a letter
- [isdigit](strings/isdigit.md) — Whether a char is a digit
- [islower](strings/islower.md) — Whether a char is a lower-case letter
- [isspace](strings/isspace.md) — Whether a char is white space
- [isupper](strings/isupper.md) — Whether a char is an upper-case letter
- [items](collections/items.md) — A dict's key and value pairs

### J

- [json_decode](json/json_decode.md) — Read JSON into a typed value
- [json_encode](json/json_encode.md) — A value as compact JSON
- [json_pretty](json/json_pretty.md) — A value as indented JSON
- [json_valid](json/json_valid.md) — Whether a string is JSON

### K

- [keys](collections/keys.md) — A dict's keys

### L

- [lcm](stats/lcm.md) — Least common multiple
- [len](builtins/len.md) — The length of a string, collection or channel
- [local_zone](time/local_zone.md) — The machine's time zone
- [localtime](system/localtime.md) — Unix seconds to a Tm in the local time zone
- [lock](sync/lock.md) — Take a lock, waiting if needed
- [log](math/log.md) — Natural logarithm
- [log10](math/log10.md) — Base-10 logarithm
- [log_debug](logging/log_debug.md) — Log a detail for debugging
- [log_error](logging/log_error.md) — Log a failure
- [log_file](logging/log_file.md) — Log to a file, with rotation
- [log_info](logging/log_info.md) — Log a normal event
- [log_level](logging/log_level.md) — Choose which lines are written
- [log_warn](logging/log_warn.md) — Log something worth a look

### M

- [map](collections/map.md) — Apply a function to each element
- [max](collections/max.md) — The largest element
- [md5](encoding/md5.md) — The MD5 hash of a string
- [mean](stats/mean.md) — The average of a list of numbers
- [median](stats/median.md) — The middle value
- [min](collections/min.md) — The smallest element
- [mkdir](files/mkdir.md) — Make a folder
- [mktime](system/mktime.md) — A Tm in the local time zone back to Unix seconds
- [mutex_new](sync/mutex_new.md) — Make a lock

### P

- [percentile](stats/percentile.md) — The value below which a percentage of the data falls
- [pop](collections/pop.md) — Remove and return the last element, in place
- [pow](math/pow.md) — A number raised to a power
- [print](builtins/print.md) — Print values on one line
- [printf](stdio/printf.md) — Print formatted text
- [putchar](stdio/putchar.md) — Write one character
- [puts](stdio/puts.md) — Write a line

### R

- [rand](system/rand.md) — A pseudo-random number
- [range](collections/range.md) — A list of consecutive ints
- [recv](builtins/recv.md) — Receive, and tell whether the channel is still open
- [reduce](collections/reduce.md) — Fold a list into one value
- [remove](files/remove.md) — Delete a file or an empty folder
- [rename](files/rename.md) — Rename or move a file or folder
- [render](templates/render.md) — Render a template file
- [render_string](templates/render_string.md) — Render a template given as text
- [resp_bytes](http/resp_bytes.md) — A binary response
- [resp_html](http/resp_html.md) — An HTML response
- [resp_json](http/resp_json.md) — A JSON response
- [resp_redirect](http/resp_redirect.md) — Send the browser to another URL
- [resp_text](http/resp_text.md) — A plain-text response
- [respond](http/respond.md) — Answer a request
- [reverse](collections/reverse.md) — Reverse a list in place
- [rfc3339](time/rfc3339.md) — A time as RFC 3339 text in a zone
- [rfc3339_parse](time/rfc3339_parse.md) — Read RFC 3339 text
- [rmdir](files/rmdir.md) — Remove an empty folder
- [round](math/round.md) — Round to the nearest whole number
- [run](process/run.md) — Run a program and collect its output

### S

- [scandir](files/scandir.md) — List a folder
- [scanf](stdio/scanf.md) — Read formatted input into variables
- [set_cookie](http/set_cookie.md) — Add a cookie to a response
- [set_diff](collections/set_diff.md) — Elements in the first set only
- [set_inter](collections/set_inter.md) — Elements in both sets
- [set_union](collections/set_union.md) — Elements in either set
- [sha256](encoding/sha256.md) — The SHA-256 hash of a string
- [sin](math/sin.md) — Sine
- [sleep](builtins/sleep.md) — Pause the current spin
- [slice](collections/slice.md) — Part of a list
- [sock_close](tcp/sock_close.md) — Close a connection
- [sock_read](tcp/sock_read.md) — Read what has arrived
- [sock_readline](tcp/sock_readline.md) — Read one line
- [sock_timeout](tcp/sock_timeout.md) — Set a deadline for reads and writes
- [sock_write](tcp/sock_write.md) — Send text
- [sort](collections/sort.md) — Sort a list in place
- [sort_by](collections/sort_by.md) — Sort a list in place with a comparison function
- [sprintf](stdio/sprintf.md) — Format text into a string
- [sqrt](math/sqrt.md) — Square root
- [srand](system/srand.md) — Seed the random numbers
- [sscanf](stdio/sscanf.md) — Read formatted values from a string
- [stddev](stats/stddev.md) — The sample standard deviation
- [str_pad](strings/str_pad.md) — Pad a string to a width
- [str_repeat](strings/str_repeat.md) — Repeat a string
- [str_replace](strings/str_replace.md) — Replace every occurrence of a string
- [strcat](strings/strcat.md) — Join two strings
- [strchr](strings/strchr.md) — Find the first position of a character
- [strcmp](strings/strcmp.md) — Compare two strings
- [strftime](system/strftime.md) — A Tm as text
- [strlen](strings/strlen.md) — The number of characters in a string
- [strncmp](strings/strncmp.md) — Compare the start of two strings
- [strrchr](strings/strrchr.md) — Find the last position of a character
- [strstr](strings/strstr.md) — Find a string inside another
- [strtol](system/strtol.md) — Read a whole string as an integer in a base
- [substr](strings/substr.md) — Part of a string
- [sum](collections/sum.md) — The total of a list of numbers
- [system](process/system.md) — Run a shell command

### T

- [tan](math/tan.md) — Tangent
- [tcp_connect](tcp/tcp_connect.md) — Connect to a TCP server
- [tcp_listen](tcp/tcp_listen.md) — Accept TCP connections
- [template_dir](templates/template_dir.md) — Choose the folder templates load from
- [time](system/time.md) — Now, in seconds since 1970
- [time_add](time/time_add.md) — A time some units later or earlier
- [time_diff](time/time_diff.md) — Whole units between two times
- [time_format](time/time_format.md) — A time as text, in a zone, with strftime codes
- [time_ms](time/time_ms.md) — Now, in milliseconds since 1970
- [time_offset](time/time_offset.md) — A zone's offset from UTC at a moment
- [time_parse](time/time_parse.md) — Read a time with strftime codes
- [tolower](strings/tolower.md) — Lower case for a char or a string
- [toupper](strings/toupper.md) — Upper case for a char or a string
- [trim](strings/trim.md) — Remove white space at both ends

### U

- [unlock](sync/unlock.md) — Give a lock back
- [url_join](encoding/url_join.md) — Follow a link from a page's URL
- [url_parse](encoding/url_parse.md) — Split a URL into its parts
- [urldecode](encoding/urldecode.md) — Decode URL-encoded text
- [urlencode](encoding/urlencode.md) — Encode text for a URL query or a form

### V

- [values](collections/values.md) — A dict's values
- [variance](stats/variance.md) — The sample variance

### W

- [wg_add](sync/wg_add.md) — Expect more spins
- [wg_done](sync/wg_done.md) — Tell a wait group one spin finished
- [wg_new](sync/wg_new.md) — Make a wait group
- [wg_wait](sync/wg_wait.md) — Wait until the count reaches 0
- [ws_accept](websockets/ws_accept.md) — Accept a WebSocket request
- [ws_close](websockets/ws_close.md) — Close a WebSocket
- [ws_connect](websockets/ws_connect.md) — Connect to a WebSocket server
- [ws_id](websockets/ws_id.md) — A number for a WebSocket
- [ws_messages](websockets/ws_messages.md) — The channel of arriving messages
- [ws_send](websockets/ws_send.md) — Send a text message
- [ws_send_bytes](websockets/ws_send_bytes.md) — Send a binary message
