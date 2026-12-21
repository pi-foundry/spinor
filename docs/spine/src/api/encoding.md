# URLs, base64 and hashes

From the [url](https://crates.io/crates/url),
[percent-encoding](https://crates.io/crates/percent-encoding),
[base64](https://crates.io/crates/base64), [md-5](https://crates.io/crates/md-5)
and [sha2](https://crates.io/crates/sha2) crates.

## Types

### Url

```c
struct Url {
    string scheme;
    string user;
    string password;
    string host;
    int port;
    string path;
    string query;
    string fragment;
    dict string string params;
}
```

A parsed URL. `port` is the one written, or the scheme's usual one (80
for `http`, 443 for `https`), or 0. `params` holds the query decoded into a
dict; `query` keeps it as written.

## Functions

| Function | Description |
| --- | --- |
| [url_parse](encoding/url_parse.md) | Split a URL into its parts |
| [url_join](encoding/url_join.md) | Follow a link from a page's URL |
| [urlencode](encoding/urlencode.md) | Encode text for a URL query or a form |
| [urldecode](encoding/urldecode.md) | Decode URL-encoded text |
| [base64_encode](encoding/base64_encode.md) | Encode text as base64 |
| [base64_decode](encoding/base64_decode.md) | Decode base64 into text |
| [base64_encode_bytes](encoding/base64_encode_bytes.md) | Encode binary data as base64 |
| [base64_decode_bytes](encoding/base64_decode_bytes.md) | Decode base64 into binary data |
| [md5](encoding/md5.md) | The MD5 hash of a string |
| [sha256](encoding/sha256.md) | The SHA-256 hash of a string |
