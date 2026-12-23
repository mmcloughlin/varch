# Notice

This project is licensed under the [MIT license](LICENSE). Some files are
derived from the third-party sources below, which have their own terms.

## Arm Architecture Data

Parts of the AArch64 target are derived from Arm's
[A-profile machine-readable architecture (MRA) data](https://developer.arm.com/Architectures/A-Profile%20Architecture#Downloads).
Arm publishes most of this data under its Non-Confidential Proprietary Notice.
Generated files under `arch/aarch64/`, and some test fixtures, are derived
from this data.

We also quote Arm's documents in a few
[test fixtures](arch/aarch64/aslgen/tests/expected) and comments. Quoted
text remains Arm's and is not covered by our license.

The [`aarchmrs`](arch/aarch64/aarchmrs) crate is generated from the schema of
Arm's open-source AARCHMRS JSON, and its doc comments are the schema's
descriptions. Arm's copyright line is at the top of the crate's
[`instructions.rs`](arch/aarch64/aarchmrs/src/instructions.rs), and the
descriptions are released under the BSD-3-Clause license:

> Redistribution and use in source and binary forms, with or without
> modification, are permitted provided that the following conditions are met:
>
> 1. Redistributions of source code must retain the above copyright notice,
>    this list of conditions and the following disclaimer.
>
> 2. Redistributions in binary form must reproduce the above copyright notice,
>    this list of conditions and the following disclaimer in the documentation
>    and/or other materials provided with the distribution.
>
> 3. Neither the name of the copyright holder nor the names of its
>    contributors may be used to endorse or promote products derived from this
>    software without specific prior written permission.
>
> THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
> AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
> IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
> ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE
> LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
> CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
> SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
> INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
> CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
> ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
> POSSIBILITY OF SUCH DAMAGE.

Derived files in this project may contain errors. Arm's architecture
specification is authoritative.

This project is not affiliated with or endorsed by Arm. Arm is a registered
trademark of Arm Limited (or its subsidiaries or affiliates) in the US
and/or elsewhere.

## BPF

Parts of the BPF target are generated from [RFC
9669](https://www.rfc-editor.org/rfc/rfc9669) and the [IANA BPF Instructions
registry](https://www.iana.org/assignments/bpf-instructions/). Generated files
under `arch/bpf/` are derived from them. The registry is dedicated to the
public domain under [CC0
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
