# Security policy

## Reporting privately

Use **Security → Report a vulnerability** in [TuxShell](https://github.com/SharpNetOps/TuxShell/security/advisories/new) if the option is available. See [GitHub's private reporting guide](https://docs.github.com/en/code-security/security-advisories/guidance-on-reporting-and-writing-information-about-vulnerabilities/privately-reporting-a-security-vulnerability).

If the option is unavailable, open a public issue titled **Private reporting channel requested** asking the maintainer to enable private reporting. Include no technical details or affected systems in that issue. Wait for a private channel before sharing details.

In the private report, include the version or commit, operating system, impact, expected behavior and minimal reproduction with disposable local data. Never include a real password, private key, credential export, profile database, access token or unredacted terminal transcript.

## Scope

Report suspected issues with server identity checks, password storage, private key handling, terminal processing, packaged binaries or the release workflow. Include the affected version even if it is older. There is no published maintenance schedule for older versions.

For a changed server key during ordinary use, stop and follow the [verification steps](docs/troubleshooting.md#the-server-key-changed). For an accidentally exposed credential, contact the account owner and revoke or rotate the credential promptly. Removing a post alone cannot invalidate a leaked secret.
