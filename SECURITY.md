# Security policy

## Supported versions

Yoru has no stable release line yet. Fixes go to the latest `main`.

## Reporting a vulnerability

Please do not report security problems in public issues or pull requests.

Report them privately through GitHub: open the repository's **Security** tab and choose **Report a vulnerability**.

Include:

- what the problem is and what it allows,
- the commit, operating system and GPU you saw it on,
- steps or a small program that reproduces it.

## What to expect

This is a small project maintained in spare time, so there is no guaranteed response time. You will get an answer as soon as possible, and credit in the fix unless you prefer not to.

## Scope

Examples of what counts:

- memory unsafety or undefined behaviour reachable from safe code,
- a crash or runaway memory use caused by untrusted input, such as text, Markdown, images or dropped files.

A problem in a dependency is best reported to that project. Tell us too if Yoru uses it in a way that exposes it.
