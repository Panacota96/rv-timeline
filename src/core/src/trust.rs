//! Trust features: RFC 3161 timestamps of the audit chain and digital signatures on PDF reports.
//!
//! Timestamp: the head of the audit chain (the last entry_hash, itself a SHA-256) is sent to a
//! time-stamping authority. The token proves the log — and every evidence hash, finding and report
//! digest recorded before it — existed at that time. Stored next to the log:
//!   timestamp-<seq>.tsr   DER response (verify: openssl ts -verify -digest <head> -in … -CAfile …)
//!   timestamp-<seq>.json  tsa, gen_time, covers_seq, head, token_sha256
//! Offline: the run completes, `timestamp_pending` is logged, `<tool> timestamp <log-dir>` adds it later.
//!
//! `verify-log` re-checks every token the audit log records (`timestamp_obtained`; a missing `.tsr` or `.json` is a
//! problem, never a skipped check) and any token file next to it that no entry records: imprint, status, and the
//! CMS signature of the TSA (signer certificate in the token, ESS signing-certificate binding, message digest over
//! TSTInfo, RSA signature, critical timeStamping-only EKU); with a CA bundle (`--tsa-ca`) also the certificate path
//! at genTime (an RFC 5280 subset: see `check_path`). Revocation is never checked.
//!
//! PDF signature: CMS detached signature (adbe.pkcs7.detached) with the examiner's .p12/.pfx (RSA keys).
//! The password is never logged.

use crate::hash::{HashAlgo, hash_bytes};
use cms::builder::{SignedDataBuilder, SignerInfoBuilder, create_signing_time_attribute};
use cms::cert::{CertificateChoices, IssuerAndSerialNumber};
use cms::signed_data::{EncapsulatedContentInfo, SignedData, SignerIdentifier};
use der::asn1::{Int, OctetString};
use der::{Any, Decode, Encode};
use rsa::pkcs1v15::{Signature, SigningKey};
use rsa::pkcs8::DecodePrivateKey;
use serde_json::{Value, json};
use sha2_legacy::{Digest, Sha256};
use spki::AlgorithmIdentifierOwned;
use std::path::Path;
use x509_cert::Certificate;
use x509_tsp::{MessageImprint, TimeStampReq, TimeStampResp, TspVersion};

pub const DEFAULT_TSA: &str = "http://timestamp.digicert.com";

#[derive(Clone, Debug, PartialEq)]
pub struct Timestamp {
    pub tsa: String,
    pub gen_time: String,
    pub covers_seq: u64,
    pub head: String,
    pub token_sha256: String,
    pub file: String,
}

impl Timestamp {
    pub fn to_json(&self) -> Value {
        json!({"tsa": self.tsa, "gen_time": self.gen_time, "covers_seq": self.covers_seq, "head": self.head,
               "token_sha256": self.token_sha256, "file": self.file})
    }
}

fn sha256_alg() -> spki::AlgorithmIdentifier<Any> {
    spki::AlgorithmIdentifier {
        oid: const_oid::db::rfc5912::ID_SHA_256,
        parameters: Some(Any::null()),
    }
}

/// 16 bytes from the operating system's random number generator (SEC-HI-02: never derived from the clock or the
/// process id), made positive by `positive_nonce`.
fn nonce() -> Result<Vec<u8>, String> {
    use rsa::rand_core::RngCore;
    let mut n = vec![0u8; 16];
    rsa::rand_core::OsRng
        .try_fill_bytes(&mut n)
        .map_err(|e| format!("no OS randomness for the timestamp nonce: {}", e))?;
    Ok(positive_nonce(n))
}

/// Sets the first byte to 0x01..=0x7f (high bit cleared, low bit set): the INTEGER is positive, and its minimal DER
/// encoding is exactly these bytes (no leading 0x00 or 0xff to strip). 126 bits stay random.
fn positive_nonce(mut n: Vec<u8>) -> Vec<u8> {
    if let Some(first) = n.first_mut() {
        *first = (*first & 0x7f) | 0x01;
    }
    n
}

pub fn build_request(digest: &[u8], nonce: &[u8]) -> Result<Vec<u8>, String> {
    let req = TimeStampReq {
        version: TspVersion::V1,
        message_imprint: MessageImprint {
            hash_algorithm: sha256_alg(),
            hashed_message: OctetString::new(digest).map_err(|e| e.to_string())?,
        },
        req_policy: None,
        nonce: Some(Int::new(nonce).map_err(|e| e.to_string())?),
        cert_req: true,
        extensions: None,
    };
    req.to_der().map_err(|e| e.to_string())
}

/// Checks a TSA response; returns gen_time (UTC, ISO 8601). With `nonce` (the request carried one), the response
/// must carry the same nonce: a missing or different one is an error (RFC 3161 §2.4.2). Malformed input is an
/// error, never a panic.
pub fn parse_response(der: &[u8], digest: &[u8], nonce: Option<&[u8]>) -> Result<String, String> {
    let resp =
        TimeStampResp::from_der(der).map_err(|e| format!("not a time-stamp response: {}", e))?;
    let status = format!("{:?}", resp.status.status);
    if !(status == "Accepted" || status == "GrantedWithMods") {
        return Err(format!("TSA refused the request: {}", status));
    }
    let token = resp.time_stamp_token.ok_or("TSA response has no token")?;
    let sd: SignedData = token
        .content
        .decode_as()
        .map_err(|e| format!("bad token: {}", e))?;
    let econtent = sd
        .encap_content_info
        .econtent
        .ok_or("token without TSTInfo")?;
    let octets: OctetString = econtent
        .decode_as()
        .map_err(|e| format!("bad TSTInfo: {}", e))?;
    let info = parse_tst_info(octets.as_bytes())?;
    if info.imprint != digest {
        return Err("the token does not cover the requested digest".into());
    }
    if let Some(want) = nonce {
        let want = Int::new(want).map_err(|e| e.to_string())?;
        match info.nonce.as_ref() {
            None => return Err("nonce missing (possible replay)".into()),
            Some(got) if got.as_slice() != want.as_bytes() => {
                return Err("nonce mismatch (possible replay)".into());
            }
            Some(_) => {}
        }
    }
    Ok(info.gen_time)
}

struct TstFields {
    imprint: Vec<u8>,
    gen_time: String,
    nonce: Option<Vec<u8>>,
}

/// Minimal DER walk over TSTInfo. Done by hand on purpose: many TSAs put fractional seconds in
/// genTime ("20261020182422.123Z"), which strict GeneralizedTime decoders reject.
/// One DER TLV at `pos` (definite length, at most 4 length bytes): (tag, content start, content end).
fn der_tlv(b: &[u8], pos: usize) -> Result<(u8, usize, usize), String> {
    let bad = || "bad DER encoding".to_string();
    let tag = *b.get(pos).ok_or_else(bad)?;
    let first = *b.get(pos + 1).ok_or_else(bad)? as usize;
    let (len, hdr) = if first < 0x80 {
        (first, 2)
    } else {
        let n = first & 0x7f;
        if n == 0 || n > 4 {
            return Err(bad());
        }
        let mut l = 0usize;
        for i in 0..n {
            l = (l << 8) | *b.get(pos + 2 + i).ok_or_else(bad)? as usize;
        }
        (l, 2 + n)
    };
    let start = pos + hdr;
    if start.checked_add(len).is_none_or(|e| e > b.len()) {
        return Err(bad());
    }
    Ok((tag, start, start + len))
}

fn parse_tst_info(der: &[u8]) -> Result<TstFields, String> {
    let tlv = der_tlv;
    let (tag, start, end) = tlv(der, 0)?;
    if tag != 0x30 {
        return Err("TSTInfo is not a SEQUENCE".into());
    }
    let mut fields = Vec::new();
    let mut pos = start;
    while pos < end {
        let (t, s, e) = tlv(der, pos)?;
        // A field never extends past the TSTInfo SEQUENCE that holds it.
        if e > end {
            return Err("bad DER encoding".into());
        }
        fields.push((t, s, e));
        pos = e;
    }
    let (t, s, e) = *fields.get(2).ok_or("TSTInfo too short")?;
    if t != 0x30 {
        return Err("bad messageImprint".into());
    }
    let (_, _, alg_end) = tlv(der, s)?;
    if alg_end > e {
        return Err("bad messageImprint".into());
    }
    let (ot, os, oe) = tlv(der, alg_end)?;
    if ot != 0x04 || oe > e {
        return Err("bad messageImprint".into());
    }
    let imprint = der[os..oe].to_vec();
    let (gt, gs, ge) = *fields.get(4).ok_or("TSTInfo without genTime")?;
    if gt != 0x18 {
        return Err("bad genTime".into());
    }
    let gen_time = gen_time_of(&der[gs..ge])?;
    let nonce = fields
        .iter()
        .skip(5)
        .find(|(t, _, _)| *t == 0x02)
        .map(|(_, s, e)| der[*s..*e].to_vec());
    Ok(TstFields {
        imprint,
        gen_time,
        nonce,
    })
}

/// genTime of a TSTInfo as ISO 8601 UTC. RFC 3161 §2.4.2: a GeneralizedTime `YYYYMMDDhhmmss[.f…]Z` (seconds
/// present, optional fraction, UTC). Checked on the bytes before any text is made of them (SEC-HI-01: a slice of a
/// non-ASCII value used to panic); anything else is an error. Trailing zeros in the fraction are tolerated. The date
/// must exist in the proleptic Gregorian calendar: year 0001 or later, and a day that the month has (29 February
/// only in a leap year), so `20260230…` or year `0000` is an error. A leap second (`:60`) exists only at 23:59 UTC,
/// so `…235960Z` is accepted and `…120060Z` is an error.
fn gen_time_of(raw: &[u8]) -> Result<String, String> {
    let bad = || "bad genTime (not a GeneralizedTime YYYYMMDDhhmmss[.fff]Z)".to_string();
    let (Some(digits), Some(rest)) = (raw.get(..14), raw.get(14..)) else {
        return Err(bad());
    };
    if !digits.iter().all(u8::is_ascii_digit) {
        return Err(bad());
    }
    match rest {
        [b'Z'] => {}
        [b'.', frac @ .., b'Z'] if !frac.is_empty() && frac.iter().all(u8::is_ascii_digit) => {}
        _ => return Err(bad()),
    }
    let n = |i: usize| u32::from(digits[i] - b'0') * 10 + u32::from(digits[i + 1] - b'0');
    let (year, month, day, hour, minute, second) =
        (n(0) * 100 + n(2), n(4), n(6), n(8), n(10), n(12));
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0, // no such month: no day is valid
    };
    let leap_second = second == 60 && hour == 23 && minute == 59;
    if year == 0
        || !(1..=days_in_month).contains(&day)
        || hour > 23
        || minute > 59
        || (second > 59 && !leap_second)
    {
        return Err(bad());
    }
    // Only ASCII digits from here on: every byte index below is a character boundary.
    let d = std::str::from_utf8(digits).map_err(|_| bad())?;
    Ok(format!(
        "{}-{}-{}T{}:{}:{}Z",
        &d[0..4],
        &d[4..6],
        &d[6..8],
        &d[8..10],
        &d[10..12],
        &d[12..14]
    ))
}

pub fn request_timestamp(digest: &[u8], url: &str) -> Result<(String, Vec<u8>), String> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err(format!("unsupported TSA URL scheme: {}", url));
    }
    let n = nonce()?;
    let body = build_request(digest, &n)?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(15)))
        .build()
        .into();
    let mut resp = agent
        .post(url)
        .header("Content-Type", "application/timestamp-query")
        .send(&body[..])
        .map_err(|e| format!("cannot reach {}: {}", url, e))?;
    let der = resp
        .body_mut()
        .with_config()
        .limit(1 << 20)
        .read_to_vec()
        .map_err(|e| format!("cannot read TSA response: {}", e))?;
    let gen_time = parse_response(&der, digest, Some(&n))?;
    Ok((gen_time, der))
}

pub fn timestamp_head(
    log_dir: &Path,
    seq: u64,
    head: &str,
    url: &str,
) -> Result<Timestamp, String> {
    let digest = crate::hash::hex_decode(head).ok_or("bad chain head")?;
    let (gen_time, der) = request_timestamp(&digest, url)?;
    // The request may travel over plain http: a token whose signature does not verify is not kept.
    verify_token(&der, &digest, None)
        .map_err(|e| format!("the token from {} does not verify: {}", url, e))?;
    let file = format!("timestamp-{:05}.tsr", seq);
    write_token_file(log_dir, &file, &der)?;
    let ts = Timestamp {
        tsa: url.into(),
        gen_time,
        covers_seq: seq,
        head: head.into(),
        token_sha256: hash_bytes(&der, HashAlgo::Sha256),
        file,
    };
    let mut text = serde_json::to_string_pretty(&ts.to_json()).expect("json");
    text.push('\n');
    write_token_file(
        log_dir,
        &format!("timestamp-{:05}.json", seq),
        text.as_bytes(),
    )?;
    Ok(ts)
}

/// Writes a token file beside its place and puts it there. A link at that place is refused, never written through.
fn write_token_file(log_dir: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    let tag = std::process::id().to_string();
    crate::case::Staged::new(log_dir.join(name), bytes, &tag)
        .and_then(|s| s.commit())
        .map_err(|e| e.to_string())
}

/// Checks the RFC 3161 tokens of the audit log at `audit_path` (see [`verify_timestamps_with`]) without trust
/// anchors (the TSA certificate chain is not validated). Returns the problems only.
pub fn verify_timestamps(audit_path: &Path) -> Vec<String> {
    verify_timestamps_with(audit_path, None).problems
}

/// Outcome of `verify_timestamps_with`: problems (any → the log does not verify) and one line per token.
#[derive(Debug, Default)]
pub struct TimestampVerification {
    pub problems: Vec<String>,
    /// One line per token whose TSA signature (and, with anchors, chain) verified.
    pub tokens: Vec<String>,
    /// One line per token known (recorded in the log or found next to it):
    /// "timestamp <gen_time> by <tsa> covers entry #<seq>".
    pub listed: Vec<String>,
    /// (covered entry, token file) for every token whose covered entry is in the log: the truncation anchors.
    pub covers: Vec<(u64, String)>,
}

/// A token file name as the tools write it (`timestamp-<seq>.tsr`): a plain name in the log folder.
fn is_token_name(name: &str) -> bool {
    name.starts_with("timestamp-")
        && name.ends_with(".tsr")
        && name.len() <= 64
        && !name.contains(['/', '\\', ':'])
        && !name.contains("..")
}

/// A token or metadata file next to the log; None when it is missing, unreadable or a link (never followed).
fn beside_log(log_dir: &Path, name: &str) -> Option<Vec<u8>> {
    std::fs::read(crate::casepath::without_links(log_dir, name).ok()?).ok()
}

/// Checks the RFC 3161 tokens of the audit log at `audit_path`, driven by the log itself so that deleting a
/// file cannot skip a check (fail closed):
///
/// 1. every `timestamp_obtained` entry names a token: its `.tsr` must be next to the log with the recorded
///    SHA-256, its `timestamp-<seq>.json` metadata must be there and agree with the entry, the entry it covers
///    must still be in the log with that hash, and the token's TSA signature (and, with `anchors` — a CA bundle,
///    `--tsa-ca` — its certificate chain at genTime) must verify;
/// 2. a `timestamp-*.json` next to the log that no entry records (the run could not record it) is checked the
///    same way from its own fields;
/// 3. a `timestamp-*.tsr` that neither an entry nor a metadata file names cannot be checked and is a problem.
///
/// Revocation of the TSA certificate is never checked.
pub fn verify_timestamps_with(
    audit_path: &Path,
    anchors: Option<&[Certificate]>,
) -> TimestampVerification {
    let log_dir = audit_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default();
    let heads = crate::audit::heads(audit_path);
    // Only the timestamp_obtained entries are used: one streaming pass keeps those, never the whole log (QA F2).
    let entries: Vec<Value> = std::fs::File::open(audit_path)
        .map(|f| {
            std::io::BufRead::lines(std::io::BufReader::new(f))
                .map_while(Result::ok)
                .filter_map(|l| serde_json::from_str::<Value>(&l).ok())
                .filter(|e| e["action"] == "timestamp_obtained")
                .collect()
        })
        .unwrap_or_default();
    let mut out = TimestampVerification::default();
    let mut named: Vec<String> = Vec::new();
    // What a token claims: listed, and (when its covered entry is in the log) a truncation anchor. Returns the
    // covered entry's hash, None (a problem) when the entry is not recorded or not in the log.
    let claim = |out: &mut TimestampVerification,
                 file: &str,
                 covers: Option<u64>,
                 tsa: &str,
                 gen_time: &str|
     -> Option<(u64, Vec<u8>)> {
        let Some(seq) = covers else {
            out.problems
                .push(format!("{}: the entry it covers is not recorded", file));
            return None;
        };
        out.listed.push(format!(
            "timestamp {} by {} covers entry #{}",
            gen_time, tsa, seq
        ));
        let Some(head) = heads.get(&seq).and_then(|h| crate::hash::hex_decode(h)) else {
            out.problems.push(format!(
                "truncated: {} covers entry #{}, which is not in the log (entries removed from the end)",
                file, seq
            ));
            return None;
        };
        if seq > 0 {
            out.covers.push((seq, file.to_string()));
        }
        Some((seq, head))
    };
    let check = |out: &mut TimestampVerification,
                 file: &str,
                 seq: u64,
                 head: &[u8],
                 tsa: &str,
                 der: &[u8]| {
        match verify_token(der, head, anchors) {
            Ok(c) => out.tokens.push(format!(
                "timestamp {} by {} covers entry #{}: {}",
                c.gen_time,
                tsa,
                seq,
                c.describe()
            )),
            Err(e) => out
                .problems
                .push(format!("{}: {} (entry #{})", file, e, seq)),
        }
    };

    // 1. Tokens the audit log records.
    for e in entries
        .iter()
        .filter(|e| e["action"] == "timestamp_obtained")
    {
        let d = &e["details"];
        let file = d["file"].as_str().unwrap_or_default();
        let at = e["seq"].as_u64().unwrap_or(0);
        if !is_token_name(file) {
            out.problems.push(format!(
                "entry #{} records timestamp token {}, which is missing or altered (not a token file name)",
                at,
                if file.is_empty() { "?" } else { file }
            ));
            continue;
        }
        if named.iter().any(|n| n == file) {
            continue;
        }
        named.push(file.to_string());
        let want = d["token_sha256"].as_str().unwrap_or_default();
        let covers = d["covers_seq"].as_u64();
        let (tsa, gen_time) = (
            d["tsa"].as_str().unwrap_or("?"),
            d["gen_time"].as_str().unwrap_or("?"),
        );
        if covers.is_some_and(|c| c >= at) {
            out.problems.push(format!(
                "entry #{} records timestamp token {} covering a later entry",
                at, file
            ));
            continue;
        }
        let claimed = claim(&mut out, file, covers, tsa, gen_time);
        let der = beside_log(&log_dir, file).unwrap_or_default();
        if der.is_empty() || hash_bytes(&der, HashAlgo::Sha256) != want {
            out.problems.push(format!(
                "entry #{} records timestamp token {}, which is missing or altered",
                at, file
            ));
            continue;
        }
        let meta_name = format!("{}.json", &file[..file.len() - 4]);
        match beside_log(&log_dir, &meta_name)
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        {
            None => out.problems.push(format!(
                "{}: its metadata {} is missing or unreadable (entry #{} records the token)",
                file, meta_name, at
            )),
            Some(m) => {
                if m["file"].as_str() != Some(file)
                    || m["token_sha256"].as_str() != Some(want)
                    || m["covers_seq"].as_u64() != covers
                {
                    out.problems.push(format!(
                        "{}: its metadata {} does not match entry #{} of the audit log",
                        file, meta_name, at
                    ));
                }
            }
        }
        if let Some((seq, head)) = claimed {
            check(&mut out, file, seq, &head, tsa, &der);
        }
    }

    // 2. and 3. Token files next to the log that no entry records.
    let mut on_disk: Vec<String> = match crate::casepath::list(&log_dir) {
        Ok(d) => d
            .iter()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("timestamp-"))
            .collect(),
        Err(e) => {
            out.problems.push(format!(
                "the log folder cannot be listed ({e}): timestamps that no entry records were not looked for"
            ));
            vec![]
        }
    };
    on_disk.sort();
    for m in on_disk.iter().filter(|n| n.ends_with(".json")) {
        let stem = &m[..m.len() - 5];
        if named.iter().any(|n| n.strip_suffix(".tsr") == Some(stem)) {
            continue;
        }
        let Some(meta) =
            beside_log(&log_dir, m).and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        else {
            out.problems
                .push(format!("{}: unreadable", log_dir.join(m).display()));
            continue;
        };
        let file = meta["file"].as_str().unwrap_or_default();
        if !is_token_name(file) {
            out.problems
                .push(format!("{}: names no token file ({:?})", m, file));
            continue;
        }
        named.push(file.to_string());
        let tsa = meta["tsa"].as_str().unwrap_or("?");
        let gen_time = meta["gen_time"].as_str().unwrap_or("?");
        let Some((seq, head)) = claim(&mut out, file, meta["covers_seq"].as_u64(), tsa, gen_time)
        else {
            continue;
        };
        let der = beside_log(&log_dir, file).unwrap_or_default();
        if hash_bytes(&der, HashAlgo::Sha256) != meta["token_sha256"].as_str().unwrap_or_default() {
            out.problems
                .push(format!("{}: token file missing or altered", file));
            continue;
        }
        check(&mut out, file, seq, &head, tsa, &der);
    }
    for t in on_disk.iter().filter(|n| n.ends_with(".tsr")) {
        if !named.iter().any(|n| n == t) {
            out.problems.push(format!(
                "{}: a timestamp token that neither the audit log nor a metadata file records (cannot be checked)",
                t
            ));
        }
    }
    out
}

// ---------------------------------------------------------------- TSA token signature (RFC 3161 / RFC 5652)

const OID_CT_TSTINFO: &str = "1.2.840.113549.1.9.16.1.4";
const OID_ATTR_CONTENT_TYPE: &str = "1.2.840.113549.1.9.3";
const OID_ATTR_MESSAGE_DIGEST: &str = "1.2.840.113549.1.9.4";
const OID_ATTR_SIGNING_CERT: &str = "1.2.840.113549.1.9.16.2.12";
const OID_ATTR_SIGNING_CERT_V2: &str = "1.2.840.113549.1.9.16.2.47";
const OID_KP_TIME_STAMPING: &str = "1.3.6.1.5.5.7.3.8";
const OID_EXT_EKU: &str = "2.5.29.37";
const OID_EXT_BASIC_CONSTRAINTS: &str = "2.5.29.19";
const OID_EXT_SKI: &str = "2.5.29.14";
const OID_SHA1: &str = "1.3.14.3.2.26";
const OID_SHA256: &str = "2.16.840.1.101.3.4.2.1";
const OID_SHA384: &str = "2.16.840.1.101.3.4.2.2";
const OID_SHA512: &str = "2.16.840.1.101.3.4.2.3";
const OID_RSA: &str = "1.2.840.113549.1.1.1";
const OID_RSA_SHA256: &str = "1.2.840.113549.1.1.11";
const OID_RSA_SHA384: &str = "1.2.840.113549.1.1.12";
const OID_RSA_SHA512: &str = "1.2.840.113549.1.1.13";

fn oid(s: &str) -> const_oid::ObjectIdentifier {
    const_oid::ObjectIdentifier::new_unwrap(s)
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Md {
    Sha1,
    Sha256,
    Sha384,
    Sha512,
}

fn md_of(o: &const_oid::ObjectIdentifier) -> Option<Md> {
    match o.to_string().as_str() {
        OID_SHA1 => Some(Md::Sha1),
        OID_SHA256 => Some(Md::Sha256),
        OID_SHA384 => Some(Md::Sha384),
        OID_SHA512 => Some(Md::Sha512),
        _ => None,
    }
}

fn md_digest(md: Md, data: &[u8]) -> Vec<u8> {
    use sha2_legacy::{Sha384, Sha512};
    match md {
        Md::Sha1 => crate::hash::hex_decode(&hash_bytes(data, HashAlgo::Sha1)).unwrap_or_default(),
        Md::Sha256 => Sha256::digest(data).to_vec(),
        Md::Sha384 => Sha384::digest(data).to_vec(),
        Md::Sha512 => Sha512::digest(data).to_vec(),
    }
}

/// RSA PKCS#1 v1.5 verification of `sig` over `data` hashed with `md`.
fn rsa_verify(
    spki: &spki::SubjectPublicKeyInfoOwned,
    md: Md,
    data: &[u8],
    sig: &[u8],
) -> Result<(), String> {
    use rsa::pkcs8::DecodePublicKey;
    let spki_der = spki.to_der().map_err(|e| e.to_string())?;
    let key = rsa::RsaPublicKey::from_public_key_der(&spki_der).map_err(|_| {
        "the signer key is not RSA (not supported: signature not checked)".to_string()
    })?;
    let scheme = match md {
        Md::Sha256 => rsa::Pkcs1v15Sign::new::<Sha256>(),
        Md::Sha384 => rsa::Pkcs1v15Sign::new::<sha2_legacy::Sha384>(),
        Md::Sha512 => rsa::Pkcs1v15Sign::new::<sha2_legacy::Sha512>(),
        Md::Sha1 => return Err("SHA-1 signatures are not supported (signature not checked)".into()),
    };
    key.verify(scheme, &md_digest(md, data), sig)
        .map_err(|_| "signature value does not verify".to_string())
}

/// Hash used by a signature algorithm: `rsaEncryption` takes the SignerInfo digest algorithm.
fn sig_md(alg: &const_oid::ObjectIdentifier, digest_md: Option<Md>) -> Result<Md, String> {
    match alg.to_string().as_str() {
        OID_RSA => digest_md.ok_or_else(|| "unsupported digest algorithm".to_string()),
        OID_RSA_SHA256 => Ok(Md::Sha256),
        OID_RSA_SHA384 => Ok(Md::Sha384),
        OID_RSA_SHA512 => Ok(Md::Sha512),
        other => Err(format!(
            "signature algorithm {} not supported (signature not checked)",
            other
        )),
    }
}

/// Children of a DER constructed value: (tag, content).
fn der_children(mut b: &[u8]) -> Result<Vec<(u8, &[u8])>, String> {
    let mut out = Vec::new();
    while !b.is_empty() {
        let (tag, s, e) = der_tlv(b, 0)?;
        out.push((tag, &b[s..e]));
        b = &b[e..];
    }
    Ok(out)
}

fn ext<'c>(cert: &'c Certificate, id: &str) -> Option<&'c x509_cert::ext::Extension> {
    cert.tbs_certificate
        .extensions
        .as_ref()?
        .iter()
        .find(|e| e.extn_id == oid(id))
}

fn subject(cert: &Certificate) -> String {
    cert.tbs_certificate.subject.to_string()
}

/// What `verify_token` established about one token.
#[derive(Debug, Clone, PartialEq)]
pub struct TokenCheck {
    pub gen_time: String,
    pub tsa_subject: String,
    /// Subject of the trust anchor the TSA certificate chains to; None = chain not validated.
    pub anchor: Option<String>,
}

impl TokenCheck {
    pub fn describe(&self) -> String {
        match &self.anchor {
            Some(a) => format!(
                "TSA signature valid (signer: {}); chain validated to {} (revocation not checked)",
                self.tsa_subject, a
            ),
            None => format!(
                "TSA signature valid (signer: {}); chain not checked (pass --tsa-ca <CA bundle> to validate it)",
                self.tsa_subject
            ),
        }
    }
}

/// Full check of a stored TSA response: status, message imprint = `digest`, then the CMS SignedData of the
/// token — eContentType id-ct-TSTInfo, one SignerInfo whose certificate is in the token, signed attributes
/// with content-type, message-digest over the TSTInfo, ESS signing-certificate (v1 or v2) binding that
/// certificate, the signature value (RSA PKCS#1 v1.5) and the timeStamping extended key usage. With
/// `anchors`, the certificate chain is also validated at genTime (signatures, validity, CA flag); revocation
/// is never checked.
pub fn verify_token(
    der: &[u8],
    digest: &[u8],
    anchors: Option<&[Certificate]>,
) -> Result<TokenCheck, String> {
    let gen_time = parse_response(der, digest, None)?;
    let resp =
        TimeStampResp::from_der(der).map_err(|e| format!("not a time-stamp response: {}", e))?;
    let token = resp.time_stamp_token.ok_or("TSA response has no token")?;
    let sd: SignedData = token
        .content
        .decode_as()
        .map_err(|e| format!("bad token: {}", e))?;
    if sd.encap_content_info.econtent_type != oid(OID_CT_TSTINFO) {
        return Err("token content is not a TSTInfo".into());
    }
    let tst: OctetString = sd
        .encap_content_info
        .econtent
        .as_ref()
        .ok_or("token without TSTInfo")?
        .decode_as()
        .map_err(|e| format!("bad TSTInfo: {}", e))?;
    let tst = tst.as_bytes();
    let si = match sd.signer_infos.0.as_slice() {
        [one] => one,
        [] => return Err("token has no SignerInfo".into()),
        _ => return Err("token has more than one SignerInfo".into()),
    };
    let certs: Vec<Certificate> = sd
        .certificates
        .as_ref()
        .map(|cs| {
            cs.0.iter()
                .filter_map(|c| match c {
                    CertificateChoices::Certificate(c) => Some(c.clone()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    let signer = certs
        .iter()
        .find(|c| match &si.sid {
            SignerIdentifier::IssuerAndSerialNumber(ias) => {
                c.tbs_certificate.issuer == ias.issuer
                    && c.tbs_certificate.serial_number == ias.serial_number
            }
            SignerIdentifier::SubjectKeyIdentifier(ski) => ext(c, OID_EXT_SKI)
                .and_then(|e| OctetString::from_der(e.extn_value.as_bytes()).ok())
                .is_some_and(|v| v.as_bytes() == ski.0.as_bytes()),
        })
        .ok_or("the TSA certificate is not in the token (signature not checked)")?;
    let tsa_subject = subject(signer);
    let digest_md = md_of(&si.digest_alg.oid);
    let attrs = si
        .signed_attrs
        .as_ref()
        .ok_or("token SignerInfo has no signed attributes")?;
    let attr = |id: &str| {
        attrs
            .iter()
            .find(|a| a.oid == oid(id))
            .and_then(|a| a.values.iter().next())
    };
    // content-type
    let ct = attr(OID_ATTR_CONTENT_TYPE).ok_or("signed attributes lack content-type")?;
    let ct: const_oid::ObjectIdentifier = ct
        .decode_as()
        .map_err(|e| format!("bad content-type: {}", e))?;
    if ct != oid(OID_CT_TSTINFO) {
        return Err("signed content-type is not id-ct-TSTInfo".into());
    }
    // message-digest over the TSTInfo
    let md =
        digest_md.ok_or_else(|| format!("digest algorithm {} not supported", si.digest_alg.oid))?;
    let want: OctetString = attr(OID_ATTR_MESSAGE_DIGEST)
        .ok_or("signed attributes lack message-digest")?
        .decode_as()
        .map_err(|e| format!("bad message-digest: {}", e))?;
    if want.as_bytes() != md_digest(md, tst).as_slice() {
        return Err("message-digest does not match the TSTInfo (token altered)".into());
    }
    // ESS signing-certificate (v2 preferred, else v1) binds the TSA certificate.
    let cert_der = signer.to_der().map_err(|e| e.to_string())?;
    let (ess, v2) = match (attr(OID_ATTR_SIGNING_CERT_V2), attr(OID_ATTR_SIGNING_CERT)) {
        (Some(a), _) => (a, true),
        (None, Some(a)) => (a, false),
        (None, None) => {
            return Err(
                "signed attributes lack the ESS signing-certificate (RFC 5816/2634)".into(),
            );
        }
    };
    let ess = ess.to_der().map_err(|e| e.to_string())?;
    let (_, s, e) = der_tlv(&ess, 0)?;
    let seq = der_children(&ess[s..e])?;
    let (_, ids) = seq.first().ok_or("empty ESS signing-certificate")?;
    let (_, first) = *der_children(ids)?
        .first()
        .ok_or("ESS signing-certificate lists no certificate")?;
    let fields = der_children(first)?;
    let (hash_md, hash) = if v2 {
        match fields.as_slice() {
            [(0x30, alg), (0x04, h), ..] => {
                let (_, os, oe) = der_tlv(alg, 0)?;
                let o = const_oid::ObjectIdentifier::from_bytes(&alg[os..oe])
                    .map_err(|e| format!("bad ESSCertIDv2 algorithm: {}", e))?;
                (
                    md_of(&o).ok_or("ESSCertIDv2 hash algorithm not supported")?,
                    *h,
                )
            }
            [(0x04, h), ..] => (Md::Sha256, *h),
            _ => return Err("bad ESSCertIDv2".into()),
        }
    } else {
        match fields.as_slice() {
            [(0x04, h), ..] => (Md::Sha1, *h),
            _ => return Err("bad ESSCertID".into()),
        }
    };
    if hash != md_digest(hash_md, &cert_der).as_slice() {
        return Err(
            "ESS signing-certificate does not match the TSA certificate in the token".into(),
        );
    }
    // Signature over the DER of the signed attributes (SET OF).
    let signed = attrs.to_der().map_err(|e| e.to_string())?;
    let smd = sig_md(&si.signature_algorithm.oid, digest_md)?;
    rsa_verify(
        &signer.tbs_certificate.subject_public_key_info,
        smd,
        &signed,
        si.signature.as_bytes(),
    )
    .map_err(|e| format!("TSA {}", e))?;
    // RFC 3161 §2.3: the TSA certificate's extendedKeyUsage is critical and contains only id-kp-timeStamping.
    check_tsa_eku(signer)?;
    let anchor = match anchors {
        None => None,
        Some(a) => Some(validate_chain(signer, &certs, a, &gen_time)?),
    };
    Ok(TokenCheck {
        gen_time,
        tsa_subject,
        anchor,
    })
}

/// RFC 3161 §2.3: "The corresponding certificate MUST contain only one instance of the extended key usage field
/// extension … with KeyPurposeID having value id-kp-timeStamping. This extension MUST be critical." Same rule as
/// rv-certcheck's token analysis and OpenSSL's `timestampsign` purpose.
fn check_tsa_eku(signer: &Certificate) -> Result<(), String> {
    let e = ext(signer, OID_EXT_EKU)
        .ok_or("the TSA certificate lacks the timeStamping extended key usage")?;
    let eku = x509_cert::ext::pkix::ExtendedKeyUsage::from_der(e.extn_value.as_bytes())
        .map_err(|_| "the TSA certificate's extended key usage is malformed".to_string())?;
    if !eku.0.contains(&oid(OID_KP_TIME_STAMPING)) {
        return Err("the TSA certificate lacks the timeStamping extended key usage".into());
    }
    if eku.0.len() != 1 {
        return Err(
            "the TSA certificate's extended key usage must contain only id-kp-timeStamping (RFC 3161 §2.3)"
                .into(),
        );
    }
    if !e.critical {
        return Err(
            "the TSA certificate's extended key usage must be critical (RFC 3161 §2.3)".into(),
        );
    }
    Ok(())
}

fn unix_of(gen_time: &str) -> Result<u64, String> {
    crate::time::rfc3339_unix(gen_time)
        .map(|t| t.max(0) as u64)
        .map_err(|e| format!("bad genTime {}: {}", gen_time, e))
}

fn check_validity(c: &Certificate, at: u64) -> Result<(), String> {
    let v = &c.tbs_certificate.validity;
    let (nb, na) = (
        v.not_before.to_unix_duration().as_secs(),
        v.not_after.to_unix_duration().as_secs(),
    );
    if at < nb || at > na {
        return Err(format!(
            "certificate {} was not valid at the token's genTime",
            subject(c)
        ));
    }
    Ok(())
}

/// Verifies that `issuer` signed `cert`.
fn signed_by(cert: &Certificate, issuer: &Certificate) -> bool {
    let Ok(tbs) = cert.tbs_certificate.to_der() else {
        return false;
    };
    let Ok(md) = sig_md(&cert.signature_algorithm.oid, None) else {
        return false;
    };
    let Some(sig) = cert.signature.as_bytes() else {
        return false;
    };
    rsa_verify(
        &issuer.tbs_certificate.subject_public_key_info,
        md,
        &tbs,
        sig,
    )
    .is_ok()
}

// ---------------------------------------------------------------- TSA certificate path (RFC 5280 subset)
//
// What is checked on the path TSA certificate → intermediates (from the token) → anchor (from --tsa-ca):
// * every signature (RSA PKCS#1 v1.5) and every certificate's validity at genTime;
// * basicConstraints cA=TRUE on every intermediate; an anchor is a CA when it has cA=TRUE, or (no
//   basicConstraints) when it is an X.509 v1 certificate or its keyUsage has keyCertSign (as OpenSSL);
// * keyCertSign when an issuer (intermediate or anchor) has a keyUsage extension;
// * pathLenConstraint of every issuer, anchor included: non-self-issued intermediates below it (RFC 5280
//   §6.1.4(l)-(m)); self-issued key-rollover certificates do not count;
// * nameConstraints of every issuer: directoryName subtrees are evaluated against the subject (and
//   directoryName subjectAltNames) of every certificate below it, except self-issued intermediates (§6.1.3(b));
//   names compared per §7.1 (attribute values of string types case-folded with whitespace collapsed). Other
//   name forms (dNSName, rfc822Name, iPAddress, URI, …) are not evaluated: a subtree of such a form while a
//   certificate below carries a name of that form (subjectAltName, or emailAddress in the subject for
//   rfc822Name) rejects the path, fail closed; subtrees with minimum/maximum are rejected too;
// * critical extensions: only those in [`HANDLED_CRITICAL`] are accepted, on every certificate of the path
//   including the anchor; any other critical extension (policyConstraints, policyMappings, inhibitAnyPolicy
//   among them: certificate-policy processing is not implemented) rejects it. A critical certificatePolicies
//   is accepted: with no policy required by the verifier and policyConstraints rejected, §6.1.5(g) succeeds
//   whatever the policies are. A critical extendedKeyUsage on a CA must allow timeStamping (or anyEKU);
// * path building tries every candidate issuer in the token and every candidate anchor in the bundle
//   (cross-signed intermediates, expired-then-renewed anchors), depth-first, at most [`MAX_PATH`] certificates
//   below the anchor, never the same certificate twice on one path, at most [`MAX_CANDIDATES`] signature checks.
// Not checked: revocation (CRL/OCSP) — never; certificate policies (see above); the extended key usage of CAs
// when not critical; algorithms other than RSA.

const OID_EXT_KEY_USAGE: &str = "2.5.29.15";
const OID_EXT_SAN: &str = "2.5.29.17";
const OID_EXT_NAME_CONSTRAINTS: &str = "2.5.29.30";
const OID_EXT_CERT_POLICIES: &str = "2.5.29.32";
const OID_EXT_AKI: &str = "2.5.29.35";
const OID_ANY_EKU: &str = "2.5.29.37.0";
const OID_EMAIL_ADDRESS: &str = "1.2.840.113549.1.9.1";

/// Critical extensions the path validation processes (any other critical extension rejects the path).
const HANDLED_CRITICAL: [&str; 8] = [
    OID_EXT_BASIC_CONSTRAINTS,
    OID_EXT_KEY_USAGE,
    OID_EXT_EKU,
    OID_EXT_NAME_CONSTRAINTS,
    OID_EXT_CERT_POLICIES,
    OID_EXT_SAN,
    OID_EXT_SKI,
    OID_EXT_AKI,
];

/// At most this many certificates below the trust anchor (the TSA certificate and its intermediates).
const MAX_PATH: usize = 8;
/// At most this many candidate issuers tried (signature checks) while building one path.
const MAX_CANDIDATES: usize = 512;

fn decode_ext<T: for<'a> Decode<'a>>(
    c: &Certificate,
    id: &str,
    what: &str,
) -> Result<Option<(T, bool)>, String> {
    match ext(c, id) {
        None => Ok(None),
        Some(e) => T::from_der(e.extn_value.as_bytes())
            .map(|v| Some((v, e.critical)))
            .map_err(|_| format!("certificate {} has a malformed {}", subject(c), what)),
    }
}

fn self_issued(c: &Certificate) -> bool {
    c.tbs_certificate.subject == c.tbs_certificate.issuer
}

/// Extensions every certificate of the path must pass: no duplicates, no unhandled critical extension, and the
/// handled ones decodable.
fn check_extensions(c: &Certificate) -> Result<(), String> {
    let exts = c.tbs_certificate.extensions.as_deref().unwrap_or_default();
    for (i, e) in exts.iter().enumerate() {
        if exts[..i].iter().any(|p| p.extn_id == e.extn_id) {
            return Err(format!(
                "certificate {} has the extension {} twice",
                subject(c),
                e.extn_id
            ));
        }
        if e.critical && !HANDLED_CRITICAL.iter().any(|h| e.extn_id == oid(h)) {
            return Err(format!(
                "certificate {} has an unsupported critical extension {} (not evaluated: rejected)",
                subject(c),
                e.extn_id
            ));
        }
    }
    use x509_cert::ext::pkix::{
        BasicConstraints, ExtendedKeyUsage, KeyUsage, SubjectAltName, constraints::NameConstraints,
    };
    decode_ext::<BasicConstraints>(c, OID_EXT_BASIC_CONSTRAINTS, "basicConstraints")?;
    decode_ext::<KeyUsage>(c, OID_EXT_KEY_USAGE, "keyUsage")?;
    decode_ext::<ExtendedKeyUsage>(c, OID_EXT_EKU, "extendedKeyUsage")?;
    decode_ext::<NameConstraints>(c, OID_EXT_NAME_CONSTRAINTS, "nameConstraints")?;
    decode_ext::<SubjectAltName>(c, OID_EXT_SAN, "subjectAltName")?;
    Ok(())
}

/// RFC 5280 §7.1 comparison of one attribute value: string types case-folded, whitespace trimmed and
/// collapsed; other types byte for byte.
fn attr_value_key(v: &Any) -> Vec<u8> {
    let raw = v.value();
    let text = match u8::from(der::Tagged::tag(v)) {
        0x0c | 0x13 | 0x16 | 0x14 => String::from_utf8(raw.to_vec()).ok(),
        0x1e if raw.len() & 1 == 0 => String::from_utf16(
            &raw.chunks(2)
                .map(|p| u16::from_be_bytes([p[0], p[1]]))
                .collect::<Vec<_>>(),
        )
        .ok(),
        _ => None,
    };
    match text {
        Some(t) => {
            let mut k = vec![b's'];
            k.extend(
                t.split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .to_lowercase()
                    .into_bytes(),
            );
            k
        }
        None => {
            let mut k = vec![b'b'];
            k.extend(v.to_der().unwrap_or_default());
            k
        }
    }
}

fn rdn_key(rdn: &x509_cert::name::RelativeDistinguishedName) -> Vec<(String, Vec<u8>)> {
    let mut k: Vec<_> = rdn
        .0
        .iter()
        .map(|a| (a.oid.to_string(), attr_value_key(&a.value)))
        .collect();
    k.sort();
    k
}

/// `name` is within the directoryName subtree `base`: base's RDNs are a prefix of name's.
fn dn_within(name: &x509_cert::name::Name, base: &x509_cert::name::Name) -> bool {
    base.0.len() <= name.0.len()
        && base
            .0
            .iter()
            .zip(name.0.iter())
            .all(|(b, n)| rdn_key(b) == rdn_key(n))
}

fn general_name_kind(g: &x509_cert::ext::pkix::name::GeneralName) -> &'static str {
    use x509_cert::ext::pkix::name::GeneralName as G;
    match g {
        G::OtherName(_) => "otherName",
        G::Rfc822Name(_) => "rfc822Name",
        G::DnsName(_) => "dNSName",
        G::DirectoryName(_) => "directoryName",
        G::EdiPartyName(_) => "ediPartyName",
        G::UniformResourceIdentifier(_) => "uniformResourceIdentifier",
        G::IpAddress(_) => "iPAddress",
        G::RegisteredId(_) => "registeredID",
    }
}

/// Checks the names of `c` against the nameConstraints `nc` of `issuer`.
fn check_names(
    c: &Certificate,
    issuer: &Certificate,
    nc: &x509_cert::ext::pkix::constraints::NameConstraints,
) -> Result<(), String> {
    use x509_cert::ext::pkix::SubjectAltName;
    use x509_cert::ext::pkix::name::GeneralName as G;
    let sans: Vec<G> = decode_ext::<SubjectAltName>(c, OID_EXT_SAN, "subjectAltName")?
        .map(|(s, _)| s.0)
        .unwrap_or_default();
    let mut dns: Vec<&x509_cert::name::Name> = Vec::new();
    if !c.tbs_certificate.subject.0.is_empty() {
        dns.push(&c.tbs_certificate.subject);
    }
    for s in &sans {
        if let G::DirectoryName(n) = s {
            dns.push(n);
        }
    }
    let has_email_attr = c
        .tbs_certificate
        .subject
        .0
        .iter()
        .any(|r| r.0.iter().any(|a| a.oid == oid(OID_EMAIL_ADDRESS)));
    let permitted = nc.permitted_subtrees.as_deref().unwrap_or_default();
    let excluded = nc.excluded_subtrees.as_deref().unwrap_or_default();
    let violation = |how: &str| {
        Err(format!(
            "certificate {} violates the name constraints of {} ({})",
            subject(c),
            subject(issuer),
            how
        ))
    };
    for st in permitted.iter().chain(excluded) {
        if st.minimum != 0 || st.maximum.is_some() {
            return Err(format!(
                "the name constraints of {} use minimum/maximum, which cannot be evaluated (rejected)",
                subject(issuer)
            ));
        }
        let kind = general_name_kind(&st.base);
        if kind == "directoryName" {
            continue;
        }
        let carries = sans.iter().any(|s| general_name_kind(s) == kind)
            || (kind == "rfc822Name" && has_email_attr);
        if carries {
            return Err(format!(
                "the {} name constraints of {} cannot be evaluated for {}, which has {} names (rejected)",
                kind,
                subject(issuer),
                subject(c),
                kind
            ));
        }
    }
    let permitted_dn: Vec<&x509_cert::name::Name> = permitted
        .iter()
        .filter_map(|s| match &s.base {
            G::DirectoryName(n) => Some(n),
            _ => None,
        })
        .collect();
    for name in &dns {
        if !permitted_dn.is_empty() && !permitted_dn.iter().any(|b| dn_within(name, b)) {
            return violation(&format!("{} is outside the permitted subtrees", name));
        }
        let excluded_dn = excluded.iter().filter_map(|s| match &s.base {
            G::DirectoryName(n) => Some(n),
            _ => None,
        });
        for b in excluded_dn {
            if dn_within(name, b) {
                return violation(&format!("{} is inside the excluded subtree {}", name, b));
            }
        }
    }
    Ok(())
}

/// Path constraints of a complete candidate path: `path[0]` is the TSA certificate, the last one the anchor.
fn check_path(path: &[&Certificate]) -> Result<(), String> {
    use x509_cert::ext::pkix::{
        BasicConstraints, ExtendedKeyUsage, KeyUsage, constraints::NameConstraints,
    };
    let n = path.len();
    for (j, c) in path.iter().enumerate().skip(1) {
        let is_anchor = j == n - 1;
        let bc = decode_ext::<BasicConstraints>(c, OID_EXT_BASIC_CONSTRAINTS, "basicConstraints")?;
        let ku = decode_ext::<KeyUsage>(c, OID_EXT_KEY_USAGE, "keyUsage")?;
        match &bc {
            Some((b, _)) if b.ca => {}
            Some(_) => {
                return Err(format!(
                    "certificate {} is not a CA (basicConstraints cA is false) but issued {}",
                    subject(c),
                    subject(path[j - 1])
                ));
            }
            None => {
                let v1 = c.tbs_certificate.version == x509_cert::certificate::Version::V1
                    && c.tbs_certificate.extensions.is_none();
                let cert_sign = ku.as_ref().is_some_and(|(k, _)| k.key_cert_sign());
                if !(is_anchor && (v1 || cert_sign)) {
                    return Err(format!(
                        "certificate {} is not a CA (no basicConstraints) but issued {}",
                        subject(c),
                        subject(path[j - 1])
                    ));
                }
            }
        }
        if ku.as_ref().is_some_and(|(k, _)| !k.key_cert_sign()) {
            return Err(format!(
                "certificate {} may not sign certificates (its keyUsage lacks keyCertSign)",
                subject(c)
            ));
        }
        if let Some(max) = bc.as_ref().and_then(|(b, _)| b.path_len_constraint) {
            let below = path[1..j].iter().filter(|x| !self_issued(x)).count();
            if below > max as usize {
                return Err(format!(
                    "certificate {} allows {} intermediate CA certificate(s) below it (pathLenConstraint), the path has {}",
                    subject(c),
                    max,
                    below
                ));
            }
        }
        let ca_eku = decode_ext::<ExtendedKeyUsage>(c, OID_EXT_EKU, "extendedKeyUsage")?;
        if ca_eku.is_some_and(|(eku, critical)| {
            critical
                && !eku
                    .0
                    .iter()
                    .any(|p| *p == oid(OID_KP_TIME_STAMPING) || *p == oid(OID_ANY_EKU))
        }) {
            return Err(format!(
                "certificate {} has a critical extended key usage without timeStamping",
                subject(c)
            ));
        }
        if let Some((nc, _)) =
            decode_ext::<NameConstraints>(c, OID_EXT_NAME_CONSTRAINTS, "nameConstraints")?
        {
            for (k, below) in path[..j].iter().enumerate() {
                if k > 0 && self_issued(below) {
                    continue;
                }
                check_names(below, c, &nc)?;
            }
        }
    }
    Ok(())
}

/// Depth-first search for a valid path (see the section comment above).
struct PathSearch<'a> {
    token: &'a [Certificate],
    anchors: &'a [Certificate],
    anchor_ders: Vec<Vec<u8>>,
    at: u64,
    tried: usize,
    first_problem: Option<String>,
    deepest: String,
}

impl<'a> PathSearch<'a> {
    fn note(&mut self, problem: String) {
        self.first_problem.get_or_insert(problem);
    }

    fn budget(&mut self) -> bool {
        self.tried += 1;
        if self.tried > MAX_CANDIDATES {
            self.note(format!(
                "more than {MAX_CANDIDATES} candidate issuers (search stopped)"
            ));
            return false;
        }
        true
    }

    fn extend(
        &mut self,
        path: &mut Vec<&'a Certificate>,
        ders: &mut Vec<Vec<u8>>,
    ) -> Option<String> {
        let cur = *path.last()?;
        if let Err(e) = check_validity(cur, self.at).and_then(|_| check_extensions(cur)) {
            self.note(e);
            return None;
        }
        self.deepest = subject(cur);
        if self.anchor_ders.contains(ders.last()?) {
            // The certificate itself is in the bundle: the path ends here.
            return match check_path(path) {
                Ok(()) => Some(subject(cur)),
                Err(e) => {
                    self.note(e);
                    None
                }
            };
        }
        for a in self.anchors {
            if a.tbs_certificate.subject != cur.tbs_certificate.issuer {
                continue;
            }
            let Ok(a_der) = a.to_der() else { continue };
            if ders.contains(&a_der) {
                continue;
            }
            if !self.budget() {
                return None;
            }
            if !signed_by(cur, a) {
                continue;
            }
            if let Err(e) = check_validity(a, self.at).and_then(|_| check_extensions(a)) {
                self.note(e);
                continue;
            }
            path.push(a);
            let r = check_path(path);
            path.pop();
            match r {
                Ok(()) => return Some(subject(a)),
                Err(e) => self.note(e),
            }
        }
        let has_issuer_in_token = self
            .token
            .iter()
            .any(|c| c.tbs_certificate.subject == cur.tbs_certificate.issuer);
        if path.len() >= MAX_PATH {
            if has_issuer_in_token {
                self.note(format!(
                    "TSA certificate chain too long (more than {MAX_PATH} certificates below the trust anchor)"
                ));
            }
            return None;
        }
        for c in self.token {
            if c.tbs_certificate.subject != cur.tbs_certificate.issuer {
                continue;
            }
            let Ok(c_der) = c.to_der() else { continue };
            if ders.contains(&c_der) {
                continue;
            }
            if !self.budget() {
                return None;
            }
            if !signed_by(cur, c) {
                continue;
            }
            path.push(c);
            ders.push(c_der);
            if let Some(anchor) = self.extend(path, ders) {
                return Some(anchor);
            }
            path.pop();
            ders.pop();
        }
        None
    }
}

/// Builds and checks a path from the TSA certificate to one of `anchors` at genTime (see the section comment
/// above for what is and is not checked). Returns the anchor's subject.
fn validate_chain(
    leaf: &Certificate,
    token_certs: &[Certificate],
    anchors: &[Certificate],
    gen_time: &str,
) -> Result<String, String> {
    let mut search = PathSearch {
        token: token_certs,
        anchors,
        anchor_ders: anchors.iter().filter_map(|a| a.to_der().ok()).collect(),
        at: unix_of(gen_time)?,
        tried: 0,
        first_problem: None,
        deepest: subject(leaf),
    };
    let leaf_der = leaf.to_der().map_err(|e| e.to_string())?;
    if let Some(anchor) = search.extend(&mut vec![leaf], &mut vec![leaf_der]) {
        return Ok(anchor);
    }
    Err(match search.first_problem {
        Some(p) => format!("TSA certificate chain not validated: {p}"),
        None => format!(
            "TSA certificate chain not validated: no trusted issuer for {} in the CA bundle",
            search.deepest
        ),
    })
}

/// Reads a CA bundle for `--tsa-ca`: PEM (one or more certificates) or a single DER certificate.
pub fn load_ca_bundle(path: &Path) -> Result<Vec<Certificate>, String> {
    let data = std::fs::read(path).map_err(|e| format!("cannot read {}: {}", path.display(), e))?;
    let certs = if data.starts_with(b"-----") || data.windows(11).any(|w| w == b"-----BEGIN ") {
        Certificate::load_pem_chain(&data)
            .map_err(|e| format!("{}: bad PEM: {}", path.display(), e))?
    } else {
        vec![
            Certificate::from_der(&data)
                .map_err(|e| format!("{}: bad DER certificate: {}", path.display(), e))?,
        ]
    };
    if certs.is_empty() {
        return Err(format!("{}: no certificate", path.display()));
    }
    Ok(certs)
}

// ---------------------------------------------------------------- PDF signatures

/// RSA PKCS#1 v1.5 signing key that always signs with blinding (fresh OS randomness per signature).
///
/// The cms builder signs through the plain `Signer` trait, which rsa 0.9 implements without blinding.
/// Blinding is the standard countermeasure to timing side channels on the private-key operation
/// (RUSTSEC-2023-0071, "Marvin"), so the examiner's key is only ever used through this wrapper. PKCS#1 v1.5
/// signatures are deterministic: blinding changes the timing, not the signature bytes.
struct BlindedSigningKey(SigningKey<Sha256>);

impl rsa::signature::Keypair for BlindedSigningKey {
    type VerifyingKey = rsa::pkcs1v15::VerifyingKey<Sha256>;
    fn verifying_key(&self) -> Self::VerifyingKey {
        self.0.verifying_key()
    }
}

impl spki::SignatureAlgorithmIdentifier for BlindedSigningKey {
    type Params = der::AnyRef<'static>;
    const SIGNATURE_ALGORITHM_IDENTIFIER: spki::AlgorithmIdentifier<Self::Params> =
        <SigningKey<Sha256> as spki::SignatureAlgorithmIdentifier>::SIGNATURE_ALGORITHM_IDENTIFIER;
}

impl rsa::signature::Signer<Signature> for BlindedSigningKey {
    fn try_sign(&self, msg: &[u8]) -> Result<Signature, rsa::signature::Error> {
        use rsa::signature::RandomizedSigner;
        self.0.try_sign_with_rng(&mut rsa::rand_core::OsRng, msg)
    }
}

pub struct PdfSigner {
    key: BlindedSigningKey,
    certs: Vec<Certificate>,
    pub subject: String,
    pub fingerprint_sha256: String,
}

impl PdfSigner {
    pub fn load(path: &Path, password: &str) -> Result<PdfSigner, String> {
        let data = std::fs::read(path)
            .map_err(|e| format!("cannot read signing certificate {}: {}", path.display(), e))?;
        let ks = p12_keystore::KeyStore::from_pkcs12(
            &data,
            password,
            p12_keystore::Pkcs12ImportPolicy::Relaxed,
        )
        .map_err(|e| {
            format!(
                "cannot load signing certificate {}: wrong password or unsupported file ({})",
                path.display(),
                e
            )
        })?;
        let (_, chain) = ks
            .private_key_chain()
            .ok_or("the certificate file contains no private key")?;
        let key = rsa::RsaPrivateKey::from_pkcs8_der(chain.key().as_der())
            .map_err(|_| "only RSA signing certificates are supported".to_string())?;
        let certs = chain
            .certs()
            .iter()
            .map(|c| Certificate::from_der(c.as_der()))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        let first = chain.certs().first().ok_or("no certificate in the file")?;
        Ok(PdfSigner {
            key: BlindedSigningKey(SigningKey::<Sha256>::new(key)),
            certs,
            subject: first.subject().to_string(),
            fingerprint_sha256: hash_bytes(first.as_der(), HashAlgo::Sha256),
        })
    }

    /// CMS SignedData (detached) over `content`, DER-encoded.
    pub fn sign_detached(&self, content: &[u8]) -> Result<Vec<u8>, String> {
        let digest = Sha256::digest(content);
        let cert = &self.certs[0];
        let eci = EncapsulatedContentInfo {
            econtent_type: const_oid::db::rfc5911::ID_DATA,
            econtent: None,
        };
        let sid = SignerIdentifier::IssuerAndSerialNumber(IssuerAndSerialNumber {
            issuer: cert.tbs_certificate.issuer.clone(),
            serial_number: cert.tbs_certificate.serial_number.clone(),
        });
        let dalg = AlgorithmIdentifierOwned {
            oid: const_oid::db::rfc5912::ID_SHA_256,
            parameters: None,
        };
        fn err<E: std::fmt::Debug>(e: E) -> String {
            format!("{:?}", e)
        }
        let mut sib = SignerInfoBuilder::new(&self.key, sid, dalg.clone(), &eci, Some(&digest))
            .map_err(err)?;
        sib.add_signed_attribute(create_signing_time_attribute().map_err(err)?)
            .map_err(err)?;
        let mut b = SignedDataBuilder::new(&eci);
        b.add_digest_algorithm(dalg).map_err(err)?;
        for c in &self.certs {
            b.add_certificate(CertificateChoices::Certificate(c.clone()))
                .map_err(err)?;
        }
        b.add_signer_info::<_, Signature>(sib).map_err(err)?;
        b.build().map_err(err)?.to_der().map_err(err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_is_valid_der_and_bad_responses_are_rejected() {
        let req = build_request(&[7u8; 32], &[1, 2, 3]).unwrap();
        assert_eq!(req[0], 0x30);
        assert!(TimeStampReq::from_der(&req).is_ok());
        assert!(parse_response(b"garbage", &[0u8; 32], None).is_err());
        assert!(request_timestamp(&[0u8; 32], "file:///etc/passwd").is_err());
        assert!(request_timestamp(&[0u8; 32], "http://127.0.0.1:9/tsr").is_err());
    }

    #[test]
    fn a_token_is_not_written_through_a_link() {
        let d = tempfile::tempdir().unwrap();
        let (logs, target) = (d.path().join("logs"), d.path().join("elsewhere"));
        std::fs::create_dir(&logs).unwrap();
        let name = "timestamp-00003.tsr";
        write_token_file(&logs, name, b"first").unwrap();
        // The file of an attempt that did not finish is replaced.
        write_token_file(&logs, name, b"token").unwrap();
        assert_eq!(std::fs::read(logs.join(name)).unwrap(), b"token");
        assert_eq!(std::fs::read_dir(&logs).unwrap().count(), 1);
        std::fs::remove_file(logs.join(name)).unwrap();
        std::fs::write(&target, "evidence").unwrap();
        if crate::casepath::tests::link_file(&target, &logs.join(name)) {
            assert!(write_token_file(&logs, name, b"token").is_err());
            assert_eq!(std::fs::read(&target).unwrap(), b"evidence");
        }
    }

    #[test]
    fn token_and_ca_bundle_inputs_are_checked() {
        assert!(verify_token(b"garbage", &[0u8; 32], None).is_err());
        // Truncated or oversized DER lengths are rejected, not read past the end.
        assert!(der_tlv(&[0x30, 0x05, 0x01], 0).is_err());
        assert!(der_tlv(&[0x30, 0x84, 0xff, 0xff, 0xff, 0xff], 0).is_err());
        assert_eq!(der_tlv(&[0x04, 0x01, 0xaa], 0), Ok((0x04, 2, 3)));
        let dir = tempfile::tempdir().unwrap();
        assert!(load_ca_bundle(&dir.path().join("missing.pem")).is_err());
        std::fs::write(dir.path().join("empty.pem"), b"-----BEGIN NOTHING-----\n").unwrap();
        assert!(load_ca_bundle(&dir.path().join("empty.pem")).is_err());
        assert_eq!(md_of(&oid(OID_SHA256)), Some(Md::Sha256));
        assert!(sig_md(&oid("1.2.840.10045.4.3.2"), Some(Md::Sha256)).is_err());
    }

    /// DER TLV (definite length) for the synthetic responses below.
    fn tlv(tag: u8, content: &[u8]) -> Vec<u8> {
        let n = content.len();
        let mut out = vec![tag];
        if n < 0x80 {
            out.push(n as u8);
        } else if n < 0x100 {
            out.extend([0x81, n as u8]);
        } else {
            out.extend([0x82, (n >> 8) as u8, n as u8]);
        }
        out.extend_from_slice(content);
        out
    }

    /// A TSTInfo with the raw genTime bytes and nonce given (synthetic data).
    fn crafted_tst_info(digest: &[u8], gen_time: &[u8], nonce: Option<&[u8]>) -> Vec<u8> {
        let o = |s: &str| tlv(0x06, oid(s).as_bytes());
        let alg = tlv(0x30, &[o(OID_SHA256), vec![0x05, 0x00]].concat());
        let imprint = tlv(0x30, &[alg, tlv(0x04, digest)].concat());
        let mut fields = [
            tlv(0x02, &[1]),
            o("1.2.3.4"),
            imprint,
            tlv(0x02, &[0x2a]),
            tlv(0x18, gen_time),
        ]
        .concat();
        if let Some(n) = nonce {
            fields.extend(tlv(0x02, n));
        }
        tlv(0x30, &fields)
    }

    /// A synthetic TimeStampResp (status granted, SignedData with no signer) around `crafted_tst_info`: enough for
    /// `parse_response`, never a token whose signature verifies.
    fn crafted_response(digest: &[u8], gen_time: &[u8], nonce: Option<&[u8]>) -> Vec<u8> {
        let o = |s: &str| tlv(0x06, oid(s).as_bytes());
        let tst = crafted_tst_info(digest, gen_time, nonce);
        let encap = tlv(
            0x30,
            &[o(OID_CT_TSTINFO), tlv(0xa0, &tlv(0x04, &tst))].concat(),
        );
        let sd = tlv(
            0x30,
            &[tlv(0x02, &[3]), vec![0x31, 0x00], encap, vec![0x31, 0x00]].concat(),
        );
        let ci = tlv(0x30, &[o("1.2.840.113549.1.7.2"), tlv(0xa0, &sd)].concat());
        tlv(0x30, &[tlv(0x30, &tlv(0x02, &[0])), ci].concat())
    }

    /// SEC-HI-01: genTime is checked on its bytes; a malformed one is an error, never a panic.
    #[test]
    fn malformed_gen_time_is_an_error_not_a_panic() {
        let d = [7u8; 32];
        let ok = |g: &[u8]| parse_response(&crafted_response(&d, g, None), &d, None);
        assert_eq!(
            ok(b"20261124120000Z"),
            Ok("2026-11-24T12:00:00Z".to_string())
        );
        assert_eq!(
            ok(b"20261020182422.123Z"),
            Ok("2026-10-20T18:24:22Z".to_string())
        );
        assert_eq!(
            ok(b"20161231235960Z"),
            Ok("2016-12-31T23:59:60Z".to_string())
        );
        let mut long_fraction = b"20261124120000.".to_vec();
        long_fraction.extend([b'5'; 300]);
        long_fraction.push(b'Z');
        assert!(ok(&long_fraction).is_ok());
        // Non-ASCII: a multi-byte character across byte 14 (the reviewer's input), inside the digits, after them.
        let mut oversized = b"20261124120000".to_vec();
        oversized.extend("é".repeat(150).as_bytes());
        for bad in [
            "1234567890123éZ".as_bytes(),
            "2026112412000éZ".as_bytes(),
            "20261124120000éZ".as_bytes(),
            "20261124120000Zé".as_bytes(),
            "２０２６1124120000Z".as_bytes(),
            &[
                0x32, 0x30, 0xff, 0xfe, 0x31, 0x31, 0x32, 0x34, 0x31, 0x32, 0x30, 0x30, 0x30, 0x30,
                b'Z',
            ],
            &oversized,
        ] {
            let r = ok(bad);
            assert!(
                r.as_ref().is_err_and(|e| e.starts_with("bad genTime")),
                "{bad:?}: {r:?}"
            );
            assert!(verify_token(&crafted_response(&d, bad, None), &d, None).is_err());
        }
        // Truncated, missing Z, wrong separators, offsets or fields out of range.
        for bad in [
            "",
            "2026",
            "2026112412000Z",
            "20261124120000",
            "20261124120000.Z",
            "20261124120000,5Z",
            "20261124120000.5",
            "20261124120000+0100",
            "20261124120000Zx",
            "2026-11-24T12:0Z",
            "20261324120000Z",
            "20261100120000Z",
            "20261124240000Z",
            "20261124126000Z",
            "20261124120061Z",
            // A leap second only exists at 23:59 UTC (CR-R018-02).
            "20261124120060Z",
            "20161231235860Z",
            "20161231225960Z",
            // Dates that do not exist (Codex on rakvor-tool-forge#24): 30 February, 29 February of a common year
            // (2025, and 1900: a century that is not a multiple of 400), 31 April, year 0000.
            "20260230120000Z",
            "20250229120000Z",
            "19000229120000Z",
            "20260431120000Z",
            "00001124120000Z",
            "00000101000000Z",
        ] {
            let r = ok(bad.as_bytes());
            assert!(
                r.as_ref().is_err_and(|e| e.starts_with("bad genTime")),
                "{bad:?}: {r:?}"
            );
        }
        // Leap days that exist (2024; 2000 is a multiple of 400), month ends, and the first possible year.
        for (good, iso) in [
            ("20240229120000Z", "2024-02-29T12:00:00Z"),
            ("20000229000000Z", "2000-02-29T00:00:00Z"),
            ("20260228235959Z", "2026-02-28T23:59:59Z"),
            ("20260430120000Z", "2026-04-30T12:00:00Z"),
            ("20261231120000Z", "2026-12-31T12:00:00Z"),
            ("00010101000000Z", "0001-01-01T00:00:00Z"),
        ] {
            assert_eq!(ok(good.as_bytes()), Ok(iso.to_string()), "{good}");
        }
        // A genTime whose DER length runs past the end of the TSTInfo (or of the input) is a DER error.
        let mut tst = crafted_tst_info(&d, b"20261124120000Z", None);
        let at = tst.len() - 15 - 1; // the genTime's length byte
        assert_eq!(tst[at - 1], 0x18);
        tst[at] = 0x7f;
        assert!(parse_tst_info(&tst).is_err());
        let mut tst = crafted_tst_info(&d, b"20261124120000Z", Some(&[0x12]));
        assert_eq!(usize::from(tst[1]) + 2, tst.len(), "short-form length");
        tst[1] -= 2; // the SEQUENCE ends inside the nonce (its last field)
        assert!(parse_tst_info(&tst).is_err());
        let full = crafted_response(&d, b"20261124120000Z", None);
        for cut in 0..full.len() {
            assert!(parse_response(&full[..cut], &d, None).is_err(), "cut {cut}");
        }
    }

    /// CR-R018-03: the messageImprint's AlgorithmIdentifier must end inside the messageImprint. Here the
    /// messageImprint SEQUENCE claims only the AlgorithmIdentifier's header and its OID, so the AlgorithmIdentifier
    /// (still a valid TLV within the TSTInfo) runs past it and ends where the TSTInfo ends. No OCTET STRING follows:
    /// without the bound, the next read would start at the end of the input and fail as a DER error instead.
    #[test]
    fn imprint_algorithm_past_the_message_imprint_is_rejected() {
        let o = tlv(0x06, oid(OID_SHA256).as_bytes());
        let alg_content = [o.clone(), vec![0x05, 0x00]].concat();
        let alg = tlv(0x30, &alg_content);
        assert!(alg.len() < 0x80, "short-form lengths");
        // messageImprint header + the AlgorithmIdentifier's header and OID; its NULL is outside the messageImprint.
        let imprint_len = 2 + o.len();
        let fields = [
            tlv(0x02, &[1]),
            tlv(0x06, oid("1.2.3.4").as_bytes()),
            vec![0x30, imprint_len as u8],
            alg,
        ]
        .concat();
        let tst = tlv(0x30, &fields);
        assert_eq!(
            parse_tst_info(&tst).err().as_deref(),
            Some("bad messageImprint")
        );
    }

    /// CR-R018-04: the first-byte fix-up keeps every nonce a positive, minimally encoded INTEGER, whatever the
    /// random first byte (the old `n[0] &= 0x7f` gave 0x00 for 0x00 and 0x80: a non-minimal INTEGER).
    #[test]
    fn nonce_first_byte_is_always_positive_and_minimal() {
        for first in [0x00u8, 0x7f, 0x80, 0xff] {
            let mut raw = vec![first];
            raw.extend([0xa5; 15]);
            let n = positive_nonce(raw.clone());
            assert_eq!(n.len(), 16);
            assert!((0x01..=0x7f).contains(&n[0]), "{first:#04x}: {n:?}");
            assert_eq!(
                &n[1..],
                &raw[1..],
                "{first:#04x}: only the first byte changes"
            );
            assert_eq!(
                Int::new(&n).unwrap().as_bytes(),
                n.as_slice(),
                "{first:#04x}"
            );
        }
        assert!(positive_nonce(Vec::new()).is_empty());
    }

    /// SEC-HI-02: the nonce comes from the OS RNG, and a request's nonce must come back (RFC 3161 §2.4.2).
    #[test]
    fn nonce_is_random_and_required_in_the_response() {
        let d = [9u8; 32];
        let g = b"20261124120000Z";
        let sent = [0x12, 0x34, 0x56];
        let without = crafted_response(&d, g, None);
        assert_eq!(
            parse_response(&without, &d, Some(&sent)),
            Err("nonce missing (possible replay)".to_string())
        );
        assert!(parse_response(&without, &d, None).is_ok());
        let matching = crafted_response(&d, g, Some(&sent));
        assert_eq!(
            parse_response(&matching, &d, Some(&sent)),
            Ok("2026-11-24T12:00:00Z".to_string())
        );
        let other = crafted_response(&d, g, Some(&[0x12, 0x34, 0x57]));
        assert_eq!(
            parse_response(&other, &d, Some(&sent)),
            Err("nonce mismatch (possible replay)".to_string())
        );
        assert!(parse_response(&matching, &[0u8; 32], Some(&sent)).is_err());
        let (a, b) = (nonce().unwrap(), nonce().unwrap());
        assert_eq!((a.len(), b.len()), (16, 16));
        assert_ne!(a, b);
        for n in [&a, &b] {
            assert!((0x01..=0x7f).contains(&n[0]), "{n:?}");
            assert_eq!(Int::new(n).unwrap().as_bytes(), n.as_slice());
            // A random nonce round-trips through a request and a response that echoes it.
            assert!(TimeStampReq::from_der(&build_request(&d, n).unwrap()).is_ok());
            assert!(parse_response(&crafted_response(&d, g, Some(n)), &d, Some(n)).is_ok());
        }
    }

    /// Review (sidecar bypass): the tokens are driven by the audit log's timestamp_obtained entries, so deleting
    /// a metadata file, pointing an entry outside the log folder or leaving an unexplained token is a problem.
    #[test]
    fn recorded_tokens_fail_closed_without_their_files() {
        let d = tempfile::tempdir().unwrap();
        let mut log = crate::audit::AuditLog::create(d.path(), "RUN-1", "t").unwrap();
        log.record("step", None, json!({})).unwrap();
        let tsr = b"not a real token";
        let sha = hash_bytes(tsr, HashAlgo::Sha256);
        log.record(
            "timestamp_obtained",
            Some("timestamp-00001.tsr"),
            json!({"file": "timestamp-00001.tsr", "token_sha256": sha, "covers_seq": 1,
                   "tsa": "t", "gen_time": "2026-01-01T00:00:00Z"}),
        )
        .unwrap();
        log.record(
            "timestamp_obtained",
            None,
            json!({"file": "../outside.tsr", "token_sha256": sha, "covers_seq": 1}),
        )
        .unwrap();
        let audit = d.path().join("audit.jsonl");
        // .tsr and metadata both missing.
        let p = verify_timestamps(&audit);
        assert!(
            p.iter().any(|x| x.contains(
                "entry #2 records timestamp token timestamp-00001.tsr, which is missing or altered"
            )),
            "{p:?}"
        );
        assert!(
            p.iter()
                .any(|x| x.contains("entry #3") && x.contains("not a token file name")),
            "{p:?}"
        );
        // .tsr back, metadata still missing: a problem, and the token is still checked.
        std::fs::write(d.path().join("timestamp-00001.tsr"), tsr).unwrap();
        let v = verify_timestamps_with(&audit, None);
        assert!(
            v.problems
                .iter()
                .any(|x| x.contains("metadata timestamp-00001.json is missing")),
            "{:?}",
            v.problems
        );
        assert!(
            v.problems
                .iter()
                .any(|x| x.starts_with("timestamp-00001.tsr: not a time-stamp response")),
            "{:?}",
            v.problems
        );
        assert_eq!(v.covers, vec![(1, "timestamp-00001.tsr".to_string())]);
        // Metadata that disagrees with the entry.
        let meta = json!({"file": "timestamp-00001.tsr", "token_sha256": sha, "covers_seq": 2});
        std::fs::write(d.path().join("timestamp-00001.json"), meta.to_string()).unwrap();
        assert!(
            verify_timestamps(&audit)
                .iter()
                .any(|x| x.contains("does not match entry #2"))
        );
        // A token nothing records.
        std::fs::write(d.path().join("timestamp-00009.tsr"), tsr).unwrap();
        assert!(
            verify_timestamps(&audit)
                .iter()
                .any(|x| x.starts_with("timestamp-00009.tsr: a timestamp token that neither"))
        );
        assert!(is_token_name("timestamp-0003.tsr"));
        for bad in [
            "../timestamp-1.tsr",
            "timestamp-1.json",
            "timestamp-a/b.tsr",
            "x.tsr",
            "timestamp-..tsr",
        ] {
            assert!(!is_token_name(bad), "{bad}");
        }
    }

    /// tests/fixtures/tsa-chains (made by make_chains.py, cross-checked with `openssl verify -purpose
    /// timestampsign`): every case reaches its expected verdict, and agrees with OpenSSL's unless the case
    /// documents why the tool is deliberately stricter (or, for path building, more thorough).
    #[test]
    fn chain_fixtures_match_expected_and_openssl() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/tsa-chains");
        let expected: Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("expected.json")).unwrap())
                .unwrap();
        let gen_time = expected["gen_time"].as_str().unwrap();
        let cases = expected["cases"].as_object().unwrap();
        assert!(cases.len() >= 30, "{}", cases.len());
        let mut wrong = Vec::new();
        for (name, case) in cases {
            let d = dir.join("cases").join(name);
            let leaf = load_ca_bundle(&d.join("leaf.pem")).unwrap().remove(0);
            let chain = if d.join("chain.pem").exists() {
                load_ca_bundle(&d.join("chain.pem")).unwrap()
            } else {
                Vec::new()
            };
            let anchors = load_ca_bundle(&d.join("anchors.pem")).unwrap();
            let got = check_tsa_eku(&leaf)
                .and_then(|_| validate_chain(&leaf, &chain, &anchors, gen_time));
            let want = case["expect"].as_str().unwrap();
            let ok = match &got {
                Ok(_) => want == "ok",
                Err(e) => want != "ok" && e.contains(want),
            };
            if !ok {
                wrong.push(format!("{name}: want {want:?}, got {got:?}"));
            }
            let openssl_ok = case["openssl"] == "ok";
            if (want == "ok") != openssl_ok && case.get("deliberate_difference").is_none() {
                wrong.push(format!(
                    "{name}: disagrees with OpenSSL ({})",
                    case["openssl"]
                ));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn blinded_signing_matches_unblinded_and_verifies() {
        use rsa::signature::{Keypair, Signer, Verifier};
        // Fresh test key; 1024 bits keeps the debug-build test fast (production keys come from the .p12).
        let mut rng = rsa::rand_core::OsRng;
        let key = rsa::RsaPrivateKey::new(&mut rng, 1024).unwrap();
        let plain = SigningKey::<Sha256>::new(key);
        let blinded = BlindedSigningKey(plain.clone());
        let msg = b"Rakvor report bytes";
        let a = blinded.try_sign(msg).unwrap();
        let b = plain.try_sign(msg).unwrap();
        assert_eq!(
            a, b,
            "PKCS#1 v1.5 is deterministic: blinding must not change the signature"
        );
        assert!(blinded.verifying_key().verify(msg, &a).is_ok());
    }
}
