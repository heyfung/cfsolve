# Chrome 158 on Windows profile

This profile is derived from two browser sessions recorded on 2026-12-06
(Asia/Shanghai). Both the Cloudflare challenge-page widget and the embedded
TruePeopleSearch search widget completed on their second POST.

`answers.json` contains the embedded-widget observations.
`challenge-page-answers.json` contains the challenge-page observations.
Both use the reference digest `0a89af4b40469607`.

The base TLS/HTTP2 emulation remains `chrome_148`. HTTP identity headers and
observed request header orders come from the successful Chrome 158 traffic.
Navigator answers, connection facts, page dimensions, media measurements, timing
intervals, and probe costs come from those recorded sessions. Unobserved layout,
transport, and request-order settings retain the validated base values.

## Sanitization

The captured WebRTC ICE password and username fragment were replaced with
synthetic values of the same lengths (24 and 4 characters). Repeated references
in the SDP and ICE candidates use the same replacement. These values are opaque
sample data; they are not credentials for a live WebRTC session.

Raw captures, completion tokens, browser cookies, proxy credentials, and local
capture paths are excluded. The profile's answer paths are relative to the
`profiles` directory. Keep this JSON file and its answer directory together.

The captured candidate passed embedded TPS Turnstile twice, a full TPS challenge
page yielding cf_clearance, and the existing Cursor widget on 2026-12-06.
After ICE parameter sanitization, the saved bundle passed TPS and Cursor widget
regression with the optimized binary. The later whole-page retry was not
challenged, so it did not issue a replacement clearance cookie on that request.
The completion tokens and clearance values remain in private temporary test artifacts.
