# Notice

This project is licensed under the [MIT license](LICENSE). Some files are
derived from the third-party sources below, which have their own terms.

## Arm Architecture Data

Parts of the AArch64 target are derived from Arm's
[A-profile machine-readable architecture (MRA) data](https://developer.arm.com/Architectures/A-Profile%20Architecture#Downloads).
Arm publishes most of this data under its Non-Confidential Proprietary Notice.
Generated files state in their header comment when they are derived from Arm's
MRA data.

We also quote Arm's documents in a few test fixtures and comments. Quoted
text remains Arm's and is not covered by our license.

The [`aarchmrs`](arch/aarch64/aarchmrs) crate is generated from the schema of
Arm's open-source AARCHMRS JSON, and its doc comments are the schema's
descriptions, released under BSD-3-Clause. See the crate's
`LICENSE-BSD-3-Clause`.

Derived files in this project may contain errors. Arm's architecture
specification is authoritative.

This project is not affiliated with or endorsed by Arm. Arm is a registered
trademark of Arm Limited (or its subsidiaries or affiliates) in the US
and/or elsewhere.

## BPF

Parts of the BPF target are generated from [RFC
9669](https://www.rfc-editor.org/rfc/rfc9669) and the [IANA BPF Instructions
registry](https://www.iana.org/assignments/bpf-instructions/). Generated files
state in their header comment when they are derived from these sources. The
registry is dedicated to the public domain under [CC0
1.0](https://creativecommons.org/publicdomain/zero/1.0/legalcode).

The BPF encoder's opcodes and names come from tables in RFC 9669, which the
[IETF Trust licenses as Code
Components](https://trustee.ietf.org/documents/trust-legal-provisions/):

> Copyright (c) 2024 IETF Trust and the persons identified as authors of
> the code. All rights reserved.
>
> Redistribution and use in source and binary forms, with or without
> modification, is permitted pursuant to, and subject to the license terms
> contained in, the Revised BSD License set forth in Section 4.c of the
> IETF Trust's Legal Provisions Relating to IETF Documents
> (<https://trustee.ietf.org/license-info>).
