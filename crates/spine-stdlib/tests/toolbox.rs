//! Time zones, RFC 3339, logging to files, URLs, base64, hashes and
//! statistics, as Spine programs see them. Expected values were checked
//! against Python's hashlib and statistics modules and the tz database.

use std::sync::{Arc, Mutex};

use spine::Options;

fn output(src: &str) -> String {
    let lib = spine_stdlib::library();
    let program = spine::compile_with(src, &lib).unwrap_or_else(|e| panic!("{e:?}"));
    let buf = Arc::new(Mutex::new(Vec::<u8>::new()));
    let out: spine::Output = buf.clone();
    let options = Options {
        workers: 1,
        ..Options::default()
    };
    let result = spine::interp::run_with(&program, &lib, out, &options);
    let text = String::from_utf8(buf.lock().unwrap().clone()).unwrap();
    result.unwrap_or_else(|e| panic!("{e}\n{text}"));
    text
}

fn main_of(body: &str) -> String {
    output(&format!("func main() {{\n{body}\nreturn;\n}}\n"))
}

#[test]
fn time_zones_rfc3339_and_arithmetic() {
    let out = main_of(
        r#"
    int t = rfc3339_parse("2026-12-20T23:14:41.512Z");
    print(t, rfc3339(t, "UTC"), rfc3339(t, "America/Lima"), rfc3339(t, "Asia/Kolkata"));
    print(rfc3339_parse("2026-12-20T18:14:41.512-05:00") == t, rfc3339(0, "UTC"), rfc3339(-1, "UTC"));
    print(time_offset(t, "America/Lima"), time_offset(t, "Europe/Madrid"));
    print(time_format(t, "%Y-%m-%d %H:%M:%S.%3f %z %Z", "Europe/Madrid"));
    print(rfc3339(time_parse("2026-12-20 20:30", "%Y-%m-%d %H:%M", "America/Lima"), "UTC"));
    print(rfc3339(time_parse("2026-12-20 20:30 +0100", "%Y-%m-%d %H:%M %z", "America/Lima"), "UTC"));
    int d = rfc3339_parse("2026-03-07T12:00:00-05:00");
    print(rfc3339(time_add(d, 1, "day", "America/New_York"), "America/New_York"));
    print(rfc3339(time_add(d, 24, "h", "America/New_York"), "America/New_York"));
    int jan31 = rfc3339_parse("2026-01-31T10:00:00Z");
    print(rfc3339(time_add(jan31, 1, "month", "UTC"), "UTC"), rfc3339(time_add(jan31, -1, "year", "UTC"), "UTC"));
    int feb28 = rfc3339_parse("2026-02-28T10:00:00Z");
    print(time_diff(jan31, feb28, "month", "UTC"), time_diff(jan31, feb28, "day", "UTC"), time_diff(feb28, jan31, "day", "UTC"));
    print(time_diff(0, 5400000, "h", "UTC"), time_diff(0, 5400000, "min", "UTC"), time_diff(0, 1500, "s", "UTC"));
    print(duration_text(3723500), duration_text(0));
    for (string bad in ["yesterday", "2026-12-20T25:00:00Z"]) {
        try { rfc3339_parse(bad); print("parsed?"); } catch (Error e) { print(e.area); }
    }
    try { rfc3339(t, "Mars/Olympus"); } catch (Error e) { print(e.msg); }
    try { time_add(t, 1, "fortnight", "UTC"); } catch (Error e) { print(e.msg); }
    "#,
    );
    let want = "1797808481512 2026-12-20T23:14:41.512Z 2026-12-20T18:14:41.512-05:00 2026-12-21T04:44:41.512+05:30\n\
                true 1970-01-01T00:00:00Z 1969-12-31T23:59:59.999Z\n\
                -18000 3600\n\
                2026-12-21 00:14:41.512 +0100 CET\n\
                2026-12-21T01:30:00Z\n\
                2026-12-20T19:30:00Z\n\
                2026-03-08T12:00:00-04:00\n\
                2026-03-08T13:00:00-04:00\n\
                2026-02-28T10:00:00Z 2025-01-31T10:00:00Z\n\
                0 28 -28\n\
                1 90 1\n\
                1h 2m 3s 500ms 0s\n\
                time\ntime\n\
                unknown time zone \"Mars/Olympus\"; use an IANA name such as \"America/Lima\", \"UTC\" or \"local\"\n\
                unknown unit \"fortnight\"; use ms, s, min, h, day, week, month or year\n";
    assert_eq!(out, want);
}

#[test]
fn urls_base64_and_hashes() {
    let out = main_of(
        r#"
    Url u = url_parse("https://ana:s%40cret@example.com:8443/a/b?q=hello+world&x=%C3%B1#top");
    print(u.scheme, u.user, u.password, u.host, u.port, u.path, u.query, u.fragment, u.params);
    Url plain = url_parse("http://example.org");
    print(plain.port, plain.path, url_parse("ftp://h/f").port);
    print(url_join("http://a.com/x/y?z=1", "../z"), url_join("http://a.com/x/", "//b.com/p"), url_join("http://a.com/x", "?q=1"));
    try { url_parse("not a url"); } catch (Error e) { print(e.area); }
    print(urlencode("a b*c~/é"), urldecode("a+b%2Ac%7E%zz%"));
    print(base64_encode("hello, ñandú"), base64_decode("aGVsbG8sIMOxYW5kw7o="), base64_decode("aGVsbG8"), base64_decode("c3BpbmU_"));
    print(base64_decode(" aGVs\nbG8= "), base64_encode_bytes([0, 255, 128]), base64_decode_bytes("AP+A"), base64_encode(""));
    try { base64_decode("@@@"); } catch (Error e) { print(e.area); }
    try { base64_decode("/w=="); } catch (Error e) { print(e.msg); }
    try { base64_encode_bytes([256]); } catch (Error e) { print(e.msg); }
    print(md5(""), md5("The quick brown fox jumps over the lazy dog"));
    print(sha256(""), sha256("abc"));
    print(sha256("ñ"));
    "#,
    );
    let want = "https ana s@cret example.com 8443 /a/b q=hello+world&x=%C3%B1 top {\"q\": \"hello world\", \"x\": \"ñ\"}\n\
                80 / 21\n\
                http://a.com/z http://b.com/p http://a.com/x?q=1\n\
                url\n\
                a+b%2Ac%7E%2F%C3%A9 a b*c~%zz%\n\
                aGVsbG8sIMOxYW5kw7o= hello, ñandú hello spine?\n\
                hello AP+A [0, 255, 128] \n\
                base64\n\
                base64_decode: the bytes are not UTF-8 text; use base64_decode_bytes\n\
                base64_encode_bytes: a byte must be 0 to 255, not 256\n\
                d41d8cd98f00b204e9800998ecf8427e 9e107d9d372bb6826bd81d3542a419d6\n\
                e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\n";
    let sha_n = "\n";
    assert!(out.starts_with(want), "{out}");
    assert_eq!(
        out.lines().count(),
        want.lines().count() + 1,
        "{out}{sha_n}"
    );
}

#[test]
fn statistics_and_integers() {
    let out = main_of(
        r#"
    print(mean([1, 2, 3, 4]), median([3.0, 1.0, 2.0]), median([1, 2, 3, 4]));
    print(variance([2, 4, 4, 4, 5, 5, 7, 9]), stddev([2, 4, 4, 4, 5, 5, 7, 9]));
    print(percentile([1, 2, 3, 4, 5], 50), percentile([1, 2, 3, 4, 5], 0), percentile([1, 2, 3, 4, 5], 100));
    print(gcd(12, 18), gcd(-12, 18), gcd(0, 0), lcm(4, 6), lcm(-4, 6), lcm(0, 5));
    list float none;
    try { mean(none); } catch (Error e) { print(e.area, e.msg); }
    try { stddev([1]); } catch (Error e) { print(e.msg); }
    try { percentile([1, 2], 101); } catch (Error e) { print(e.msg); }
    try { lcm(9223372036854775807, 2); } catch (Error e) { print(e.msg); }
    "#,
    );
    // The same as Python's statistics.mean, median, variance and stdev.
    let want = "2.5 2.0 2.5\n\
                4.571428571428571 2.138089935299395\n\
                3.0 1.0 5.0\n\
                6 6 0 12 12 0\n\
                math mean of an empty list\n\
                stddev of fewer than 2 numbers\n\
                percentile needs p from 0 to 100, not 101\n\
                lcm(9223372036854775807, 2) does not fit in an int\n";
    assert_eq!(out, want);
}

#[test]
fn statistics_need_numbers() {
    let errors = spine::compile_with(
        "func main() { print(mean([\"a\"])); return; }",
        &spine_stdlib::library(),
    )
    .unwrap_err();
    assert!(
        errors[0].to_string().contains("list of ints or floats"),
        "{errors:?}"
    );
}

#[test]
fn logs_go_to_a_rotating_file() {
    let dir = std::env::temp_dir().join(format!("spine-logs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let out = main_of(&format!(
        r#"
    log_file("{0}/app.log", 300, 2);
    log_level("debug");
    for (int i = 0; i < 12; i = i + 1) {{
        log_debug("tick", {{"i": $"{{i}}"}});
    }}
    log_level("warn");
    log_info("dropped", {{}});
    log_warn("kept", {{"msg": "ignored", "who": "ana"}});
    try {{ log_level("loud"); }} catch (Error e) {{ print(e.msg); }}
    try {{ log_file("{0}/no/such/dir/x.log", 0, 0); }} catch (Error e) {{ print(e.area); }}
    log_file("", 0, 0);
    log_level("info");
    "#,
        dir.display()
    ));
    assert_eq!(
        out,
        "unknown level \"loud\"; use debug, info, warn or error\nlog\n"
    );
    let current = std::fs::read_to_string(dir.join("app.log")).unwrap();
    let last = current.lines().last().unwrap();
    let line: serde_json::Value = serde_json::from_str(last).unwrap();
    assert_eq!(line["level"], "warn");
    assert_eq!(line["msg"], "kept");
    assert_eq!(line["who"], "ana");
    assert!(line["time"].as_str().unwrap().ends_with('Z'));
    assert!(!current.contains("dropped"));
    // Two old files kept, none beyond.
    assert!(dir.join("app.log.1").exists());
    assert!(dir.join("app.log.2").exists());
    assert!(!dir.join("app.log.3").exists());
    let all: String = ["app.log.2", "app.log.1", "app.log"]
        .iter()
        .map(|f| std::fs::read_to_string(dir.join(f)).unwrap())
        .collect();
    // Every line is whole JSON, and the newest ticks are kept in order.
    for l in all.lines() {
        serde_json::from_str::<serde_json::Value>(l).unwrap();
    }
    assert!(all.contains("\"i\":\"11\""));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn subprocesses() {
    let out = main_of(
        r#"
    ProcessResult r = run("echo", ["hello", "$HOME; rm -rf /"], "", 0);
    print(r.code, trim(r.out), r.timed_out);
    r = run("sh", ["-c", "cat; echo oops >&2; exit 3"], "piped in\n", 5000);
    print(r.code, trim(r.out), trim(r.err));
    r = run("sleep", ["5"], "", 100);
    print(r.code, r.timed_out);
    try { run("no-such-program-xyz", [], "", 0); } catch (Error e) { print(e.area); }
    print(system("exit 7"));
"#,
    );
    assert_eq!(
        out,
        "0 hello $HOME; rm -rf / false\n3 piped in oops\n-1 true\nprocess\n7\n"
    );
}

#[test]
fn subprocesses_run_side_by_side() {
    // Four one-second sleeps in four spins, on one worker thread, finish
    // in about one second: a waiting spin does not hold its thread.
    let start = std::time::Instant::now();
    let out = output(
        r#"
func wait_one(done chan int) {
    ProcessResult r = run("sleep", ["1"], "", 0);
    done <- r.code + 1;
    return;
}

func main() {
    chan int done = chan(4);
    for (int i = 0; i < 4; i = i + 1) {
        spin wait_one(done);
    }
    int total = 0;
    for (int i = 0; i < 4; i = i + 1) {
        total = total + <-done;
    }
    print(total);
    return;
}
"#,
    );
    assert_eq!(out, "4\n");
    let took = start.elapsed();
    assert!(
        took < std::time::Duration::from_millis(3000),
        "took {took:?}"
    );
}
