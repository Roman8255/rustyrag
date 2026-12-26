# Security

RustyRag holds copies of your documents. Treat the computer and the library folder accordingly.

## The library

- It is **not encrypted**. Anyone who can read your user account can read it. Use disk encryption.
- Removing a document deletes the library copy and its passages from the database. It is not a secure erase: traces
  can remain in the database file or on the disk.
- Files you add are parsed by third-party libraries. There are size limits and crash protection, but be careful with
  files from people you do not trust.
- Written answers are produced from document text. A document could contain text that tries to steer the answer, so
  check important facts in the file.

## The web version (`--serve`, Docker)

- It listens on `127.0.0.1` by default and refuses to listen on other addresses without `RUSTYRAG_PASSWORD`.
  Choose a long one.
- It uses **plain HTTP** with Basic authentication: on a network the password and the documents travel unencrypted.
  Use it only on a network you trust, or put a TLS reverse proxy in front. Do not expose it to the internet.
- Requests with a host name other than `localhost` or an IP address are refused unless the name is in
  `RUSTYRAG_ALLOWED_HOSTS` (protection against DNS rebinding). Changes from other websites open in a browser are refused. Without a password, any program or
  user on that computer can still reach the server, read the documents and change the library.
- Everybody who knows the password sees and can remove everything. There are no separate users.
- The `docker-compose.yml` in this repository publishes the port on `127.0.0.1` only.

## Downloads

Models come from `huggingface.co`, pinned to a revision; sizes are checked and large files are verified by SHA-256.
Building from source also downloads dependencies and ONNX Runtime. The app is not signed with a developer certificate
and not notarised.

## Reporting a problem

Please open a private security advisory on GitHub (*Security → Report a vulnerability*) instead of a public issue.
Never attach real documents.
