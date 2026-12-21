# http_tls

**http_tls** — Serve HTTPS

## Description

```c
func http_tls(s HttpServer, cert_file string, key_file string)
```

Serves HTTPS with a certificate chain and a private key from PEM files,
using rustls. Spine does not get or renew certificates: obtain them
elsewhere (for example with certbot) and restart the program after a
renewal, or run plain HTTP behind a proxy such as Caddy.

## Parameters

- `s`: The server, before `http_start`.
- `cert_file`: The certificate chain, in PEM.
- `key_file`: The private key, in PEM.

## Return values

Nothing.

## Errors

Throws an `Error` with area `"http"` if the files cannot be read or do not match.

## Examples

**Example #1**

```c
func main() {
    HttpServer s = http_server(":443");
    http_tls(s, "/etc/letsencrypt/live/example.com/fullchain.pem",
             "/etc/letsencrypt/live/example.com/privkey.pem");
    return;
}
```

---

Part of [HTTP](../http.md).
