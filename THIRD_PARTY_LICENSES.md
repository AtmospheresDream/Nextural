# Third-party licences

Nextural ships the following third-party code. Each entry names the folder it lives in, the upstream version and the licence text that applies.

## Luau

- Folder: `third_party/luau/` (Common, Ast, Bytecode, Compiler, VM, Config and Analysis)
- Upstream: https://github.com/luau-lang/luau, tag `0.749`, commit `5d0e79e61d11ac01888802afabf2476d4e18a0f4`
- Used by: `src/luau/` (the mod script host), linked statically into the loader DLL, and `editor/` (Quarry), which links all seven folders statically
- Licence: MIT. Luau is derived from Lua 5.1, so both copyright lines apply. The upstream files are `third_party/luau/LICENSE.txt` and `third_party/luau/lua_LICENSE.txt`.

```
MIT License

Copyright (c) 2019-2026 Roblox Corporation
Copyright (c) 1994–2019 Lua.org, PUC-Rio.

Permission is hereby granted, free of charge, to any person obtaining a copy of
this software and associated documentation files (the "Software"), to deal in
the Software without restriction, including without limitation the rights to
use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies
of the Software, and to permit persons to whom the Software is furnished to do
so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## ed25519-compact

- Folder: `third_party/ed25519-compact/` (the sources are unchanged; `Cargo.toml` leaves out the optional crates that Nextural does not use)
- Upstream: https://github.com/jedisct1/rust-ed25519-compact, version `2.6.0` from crates.io, commit `c0acfdb30b0a5586232b9ed9555498a3b115d48c`, SHA-256 of the package `1454db4f2edb7f0e8fe0c5b375b0c978fc63244cc9f010d160e417eb10139aa8`
- Used by: `rust/src/get/`, which checks the signature of the mod list, linked statically into the loader DLL
- Licence: MIT. The upstream file is `third_party/ed25519-compact/LICENSE`.

```
MIT License

Copyright (c) 2020-2026 Frank Denis

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Rust crates in the modding tools

`nextural-mcp`, `nxmap` and `nextural-publish` link these crates statically. They are fetched by Cargo, not kept in this repository, and no part of the loader uses them. Each is used under the MIT licence, whose permission text is the one quoted above for Luau.

| Crate | Version | Upstream | Copyright line |
|-|-|-|-|
| serde_json | 1.0.157 | https://github.com/serde-rs/json | none given |
| serde_core | 1.0.230 | https://github.com/serde-rs/serde | none given |
| itoa | 1.0.19 | https://github.com/dtolnay/itoa | none given |
| zmij | 1.0.23 | https://github.com/dtolnay/zmij | none given |
| memchr | 2.8.4 | https://github.com/BurntSushi/memchr | Copyright (c) 2015 Andrew Gallant |

`nextural-check` links Luau, so the Luau entry applies to it as well.

## Quarry, the map editor

Quarry (`editor/`) links what `nxmap` links, Luau, ed25519-compact, and the parts below, all of them statically.

### SDL

- Upstream: https://github.com/libsdl-org/SDL, release `3.4.22`, SHA-256 of the package `60311d7eb782ba4db8dcf29c01c25e04071973a464a31dd96016dcdbe3ec9427`. `editor/sdl3/build` fetches and builds it, nothing of it is kept here
- Used by: `editor/src/window.rs`, for the window, the events, the clipboard and the file dialogs
- Licence: zlib

```
Copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>

This software is provided 'as-is', without any express or implied
warranty.  In no event will the authors be held liable for any damages
arising from the use of this software.

Permission is granted to anyone to use this software for any purpose,
including commercial applications, and to alter it and redistribute it
freely, subject to the following restrictions:

1. The origin of this software must not be misrepresented; you must not
   claim that you wrote the original software. If you use this software
   in a product, an acknowledgment in the product documentation would be
   appreciated but is not required.
2. Altered source versions must be plainly marked as such, and must not be
   misrepresented as being the original software.
3. This notice may not be removed or altered from any source distribution.
```

SDL contains code of others. What of it can end up in Quarry:

| Part | Licence |
|-|-|
| `SDL_rotate.c`, from SDL_gfx, Copyright (C) 2001-2011 Andreas Schiffler | the zlib text above |
| `controller_type.c`, Copyright (C) Valve Corporation | the zlib text above |
| `stb_image.h`, `miniz.h`, `SDL_malloc.c` | public domain |
| Headers of the Khronos Group for OpenGL, EGL and Vulkan | Apache 2.0, below, or MIT |
| `imKStoUCS.c`, `edid-parse.c` and most Wayland protocols, Linux only | MIT, quoted above for Luau, with the copyright lines below |
| `xsettings-client.c` and the Wayland protocol `text-input-unstable-v3`, Linux only | the permission text below |
| `yuv2rgb` | BSD, below |
| `libm` | the text of Sun Microsystems below |

```
Copyright (C) 2003-2006,2008 Jamey Sharp, Josh Triplett
Copyright (c) 2009 Red Hat, Inc.
Copyright 1990-1992,1999,2000,2004,2009,2010 Oracle and/or its affiliates.
Copyright 2007 Red Hat, Inc.
Copyright (c) 2012, 2013 Intel Corporation
Copyright (c) 2015, 2016 Jan Arne Petersen
Copyright (c) 2015, 2016 Red Hat
Copyright (c) 2017, 2018 Red Hat, Inc.
Copyright (c) 2020 Aleix Pol Gonzalez
Copyright (c) 2020 AMD
Copyright (c) 2020 Carlos Garnacho
Copyright (c) 2020-2024 Collabora, Ltd.
Copyright (c) 2024 David Edmundson
Copyright (c) 2019 Erwin Burema
Copyright (c) 2010-2011 Intel Corporation
Copyright (c) 2013 Jasper St. Pierre
Copyright (c) 2014 Jonas Ådahl
Copyright (c) 2023 Joshua Ashton for Valve Software
Copyright (c) 2022 Kenny Levinsen
Copyright (c) 2008-2011 Kristian Høgsberg
Copyright (c) 2024 Matthias Klumpp
Copyright (c) 2024 Neal Gompa
Copyright (c) 2018 Purism SPC
Copyright (c) 2013 Rafael Antognolli
Copyright (c) 2017 Red Hat Inc.
Copyright (c) 2022-2025 Red Hat, Inc.
Copyright (c) 2015 Samsung Electronics Co., Ltd
Copyright (c) 2019 Sebastian Wick
Copyright (c) 2023 Simon Ser
Copyright (c) 2014 Stephen "Lyude" Chandler Paul
Copyright (c) 2018 The Chromium Authors
Copyright (c) 2024 Vlad Zahorodnii
Copyright (c) 2024 Xaver Hugl
```

```
Copyright (c) 2001, 2007 Red Hat, Inc.
Copyright 2024 Igalia S.L.
Copyright (c) 2012, 2013 Intel Corporation
Copyright (c) 2015, 2016 Jan Arne Petersen
Copyright (c) 2017, 2018 Red Hat, Inc.
Copyright (c) 2018 Purism SPC

Permission to use, copy, modify, distribute, and sell this software and its
documentation for any purpose is hereby granted without fee, provided that
the above copyright notice appear in all copies and that both that
copyright notice and this permission notice appear in supporting
documentation, and that the name of Red Hat not be used in advertising or
publicity pertaining to distribution of the software without specific,
written prior permission.  Red Hat makes no representations about the
suitability of this software for any purpose.  It is provided "as is"
without express or implied warranty.

RED HAT DISCLAIMS ALL WARRANTIES WITH REGARD TO THIS SOFTWARE, INCLUDING ALL
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS, IN NO EVENT SHALL RED HAT
BE LIABLE FOR ANY SPECIAL, INDIRECT OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN ACTION
OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF OR IN
CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.
```

```
Copyright (c) 2016, Adrien Descamps
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

* Redistributions of source code must retain the above copyright notice, this
  list of conditions and the following disclaimer.

* Redistributions in binary form must reproduce the above copyright notice,
  this list of conditions and the following disclaimer in the documentation
  and/or other materials provided with the distribution.

* Neither the name of yuv2rgb nor the names of its
  contributors may be used to endorse or promote products derived from
  this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

```
Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.

Developed at SunPro, a Sun Microsystems, Inc. business.
Permission to use, copy, modify, and distribute this
software is freely granted, provided that this notice
is preserved.
```

### Crates

Cargo fetches them, nothing of them is kept here.

| Crate | Version | Upstream | Licence | Copyright line |
|-|-|-|-|-|
| glow | 0.17.0 | https://github.com/grovesNL/glow | MIT, quoted above for Luau | none given |
| ttf-parser | 0.25.1 | https://github.com/harfbuzz/ttf-parser | MIT, quoted above for Luau | Copyright (c) 2018 Yevhenii Reizner |
| ab_glyph | 0.2.33 | https://github.com/alexheretic/ab-glyph | Apache 2.0, below | none given |
| ab_glyph_rasterizer | 0.1.10 | https://github.com/alexheretic/ab-glyph | Apache 2.0, below | none given |
| owned_ttf_parser | 0.25.3 | https://github.com/alexheretic/owned-ttf-parser | Apache 2.0, below | none given |

```
                                 Apache License
                           Version 2.0, January 2004
                        http://www.apache.org/licenses/

   TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION

   1. Definitions.

      "License" shall mean the terms and conditions for use, reproduction,
      and distribution as defined by Sections 1 through 9 of this document.

      "Licensor" shall mean the copyright owner or entity authorized by
      the copyright owner that is granting the License.

      "Legal Entity" shall mean the union of the acting entity and all
      other entities that control, are controlled by, or are under common
      control with that entity. For the purposes of this definition,
      "control" means (i) the power, direct or indirect, to cause the
      direction or management of such entity, whether by contract or
      otherwise, or (ii) ownership of fifty percent (50%) or more of the
      outstanding shares, or (iii) beneficial ownership of such entity.

      "You" (or "Your") shall mean an individual or Legal Entity
      exercising permissions granted by this License.

      "Source" form shall mean the preferred form for making modifications,
      including but not limited to software source code, documentation
      source, and configuration files.

      "Object" form shall mean any form resulting from mechanical
      transformation or translation of a Source form, including but
      not limited to compiled object code, generated documentation,
      and conversions to other media types.

      "Work" shall mean the work of authorship, whether in Source or
      Object form, made available under the License, as indicated by a
      copyright notice that is included in or attached to the work
      (an example is provided in the Appendix below).

      "Derivative Works" shall mean any work, whether in Source or Object
      form, that is based on (or derived from) the Work and for which the
      editorial revisions, annotations, elaborations, or other modifications
      represent, as a whole, an original work of authorship. For the purposes
      of this License, Derivative Works shall not include works that remain
      separable from, or merely link (or bind by name) to the interfaces of,
      the Work and Derivative Works thereof.

      "Contribution" shall mean any work of authorship, including
      the original version of the Work and any modifications or additions
      to that Work or Derivative Works thereof, that is intentionally
      submitted to Licensor for inclusion in the Work by the copyright owner
      or by an individual or Legal Entity authorized to submit on behalf of
      the copyright owner. For the purposes of this definition, "submitted"
      means any form of electronic, verbal, or written communication sent
      to the Licensor or its representatives, including but not limited to
      communication on electronic mailing lists, source code control systems,
      and issue tracking systems that are managed by, or on behalf of, the
      Licensor for the purpose of discussing and improving the Work, but
      excluding communication that is conspicuously marked or otherwise
      designated in writing by the copyright owner as "Not a Contribution."

      "Contributor" shall mean Licensor and any individual or Legal Entity
      on behalf of whom a Contribution has been received by Licensor and
      subsequently incorporated within the Work.

   2. Grant of Copyright License. Subject to the terms and conditions of
      this License, each Contributor hereby grants to You a perpetual,
      worldwide, non-exclusive, no-charge, royalty-free, irrevocable
      copyright license to reproduce, prepare Derivative Works of,
      publicly display, publicly perform, sublicense, and distribute the
      Work and such Derivative Works in Source or Object form.

   3. Grant of Patent License. Subject to the terms and conditions of
      this License, each Contributor hereby grants to You a perpetual,
      worldwide, non-exclusive, no-charge, royalty-free, irrevocable
      (except as stated in this section) patent license to make, have made,
      use, offer to sell, sell, import, and otherwise transfer the Work,
      where such license applies only to those patent claims licensable
      by such Contributor that are necessarily infringed by their
      Contribution(s) alone or by combination of their Contribution(s)
      with the Work to which such Contribution(s) was submitted. If You
      institute patent litigation against any entity (including a
      cross-claim or counterclaim in a lawsuit) alleging that the Work
      or a Contribution incorporated within the Work constitutes direct
      or contributory patent infringement, then any patent licenses
      granted to You under this License for that Work shall terminate
      as of the date such litigation is filed.

   4. Redistribution. You may reproduce and distribute copies of the
      Work or Derivative Works thereof in any medium, with or without
      modifications, and in Source or Object form, provided that You
      meet the following conditions:

      (a) You must give any other recipients of the Work or
          Derivative Works a copy of this License; and

      (b) You must cause any modified files to carry prominent notices
          stating that You changed the files; and

      (c) You must retain, in the Source form of any Derivative Works
          that You distribute, all copyright, patent, trademark, and
          attribution notices from the Source form of the Work,
          excluding those notices that do not pertain to any part of
          the Derivative Works; and

      (d) If the Work includes a "NOTICE" text file as part of its
          distribution, then any Derivative Works that You distribute must
          include a readable copy of the attribution notices contained
          within such NOTICE file, excluding those notices that do not
          pertain to any part of the Derivative Works, in at least one
          of the following places: within a NOTICE text file distributed
          as part of the Derivative Works; within the Source form or
          documentation, if provided along with the Derivative Works; or,
          within a display generated by the Derivative Works, if and
          wherever such third-party notices normally appear. The contents
          of the NOTICE file are for informational purposes only and
          do not modify the License. You may add Your own attribution
          notices within Derivative Works that You distribute, alongside
          or as an addendum to the NOTICE text from the Work, provided
          that such additional attribution notices cannot be construed
          as modifying the License.

      You may add Your own copyright statement to Your modifications and
      may provide additional or different license terms and conditions
      for use, reproduction, or distribution of Your modifications, or
      for any such Derivative Works as a whole, provided Your use,
      reproduction, and distribution of the Work otherwise complies with
      the conditions stated in this License.

   5. Submission of Contributions. Unless You explicitly state otherwise,
      any Contribution intentionally submitted for inclusion in the Work
      by You to the Licensor shall be under the terms and conditions of
      this License, without any additional terms or conditions.
      Notwithstanding the above, nothing herein shall supersede or modify
      the terms of any separate license agreement you may have executed
      with Licensor regarding such Contributions.

   6. Trademarks. This License does not grant permission to use the trade
      names, trademarks, service marks, or product names of the Licensor,
      except as required for reasonable and customary use in describing the
      origin of the Work and reproducing the content of the NOTICE file.

   7. Disclaimer of Warranty. Unless required by applicable law or
      agreed to in writing, Licensor provides the Work (and each
      Contributor provides its Contributions) on an "AS IS" BASIS,
      WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or
      implied, including, without limitation, any warranties or conditions
      of TITLE, NON-INFRINGEMENT, MERCHANTABILITY, or FITNESS FOR A
      PARTICULAR PURPOSE. You are solely responsible for determining the
      appropriateness of using or redistributing the Work and assume any
      risks associated with Your exercise of permissions under this License.

   8. Limitation of Liability. In no event and under no legal theory,
      whether in tort (including negligence), contract, or otherwise,
      unless required by applicable law (such as deliberate and grossly
      negligent acts) or agreed to in writing, shall any Contributor be
      liable to You for damages, including any direct, indirect, special,
      incidental, or consequential damages of any character arising as a
      result of this License or out of the use or inability to use the
      Work (including but not limited to damages for loss of goodwill,
      work stoppage, computer failure or malfunction, or any and all
      other commercial damages or losses), even if such Contributor
      has been advised of the possibility of such damages.

   9. Accepting Warranty or Additional Liability. While redistributing
      the Work or Derivative Works thereof, You may choose to offer,
      and charge a fee for, acceptance of support, warranty, indemnity,
      or other liability obligations and/or rights consistent with this
      License. However, in accepting such obligations, You may act only
      on Your own behalf and on Your sole responsibility, not on behalf
      of any other Contributor, and only if You agree to indemnify,
      defend, and hold each Contributor harmless for any liability
      incurred by, or claims asserted against, such Contributor by reason
      of your accepting any such warranty or additional liability.

   END OF TERMS AND CONDITIONS
```

### Arimo

- Files: `editor/fonts/Arimo-Regular.ttf` and `editor/fonts/Arimo-Bold.ttf`, version 1.33, unchanged, built into the program
- Upstream: https://github.com/googlefonts/Arimo
- Licence: SIL Open Font License 1.1

```
Copyright 2010 Google Inc. All Rights Reserved.

SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007

PREAMBLE

The goals of the Open Font License (OFL) are to stimulate
worldwide development of collaborative font projects,
to support the font creation efforts
of academic and linguistic communities,
and to provide a free and open framework
in which fonts may be shared and improved
in partnership with others.

The OFL allows the licensed fonts to be used, studied,
modified and redistributed freely
as long as they are not sold by themselves.
The fonts, including any derivative works,
can be bundled, embedded,
redistributed and/or sold with any software
provided that any reserved names are not used
by derivative works.
The fonts and derivatives, however,
cannot be released under any other type of license.
The requirement for fonts to remain under this license
does not apply to any document
created using the fonts or their derivatives.

DEFINITIONS

"Font Software" refers to the set of files
released by the Copyright Holder(s) under this license
and clearly marked as such.
This may include source files, build scripts and documentation.

"Reserved Font Name" refers to any names specified as such
after the copyright statement(s).

"Original Version" refers to the collection
of Font Software components
as distributed by the Copyright Holder(s).

"Modified Version" refers to any derivative
made by adding to, deleting, or substituting --
in part or in whole --
any of the components of the Original Version,
by changing formats
or by porting the Font Software to a new environment.

"Author" refers to any designer, engineer, programmer,
technical writer or other person
who contributed to the Font Software.

PERMISSION & CONDITIONS

Permission is hereby granted, free of charge,
to any person obtaining a copy of the Font Software,
to use, study, copy, merge, embed, modify, redistribute,
and sell modified and unmodified copies of the Font Software,
subject to the following conditions:

1) Neither the Font Software nor any of its individual components,
in Original or Modified Versions,
may be sold by itself.

2) Original or Modified Versions of the Font Software
may be bundled, redistributed and/or sold with any software,
provided that each copy contains the above copyright notice
and this license.
These can be included either as stand-alone text files,
human-readable headers or in the appropriate
machine-readable metadata fields within text or binary files
as long as those fields can be easily viewed by the user.

3) No Modified Version of the Font Software may use
the Reserved Font Name(s)
unless explicit written permission is granted
by the corresponding Copyright Holder.
This restriction only applies to the primary font name
as presented to the users.

4) The name(s) of the Copyright Holder(s)
or the Author(s) of the Font Software
shall not be used to promote,
endorse or advertise any Modified Version,
except to acknowledge the contribution(s)
of the Copyright Holder(s) and the Author(s)
or with their explicit written permission.

5) The Font Software,
modified or unmodified, in part or in whole,
must be distributed entirely under this license,
and must not be distributed under any other license.
The requirement for fonts to remain under this license
does not apply to any document
created using the Font Software.

TERMINATION

This license becomes null and void
if any of the above conditions are not met.

DISCLAIMER

THE FONT SOFTWARE IS PROVIDED "AS IS",
WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED,
INCLUDING BUT NOT LIMITED TO
ANY WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT
OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT.
IN NO EVENT SHALL THE COPYRIGHT HOLDER BE LIABLE
FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
INCLUDING ANY GENERAL, SPECIAL, INDIRECT,
INCIDENTAL, OR CONSEQUENTIAL DAMAGES,
WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE,
ARISING FROM, OUT OF THE USE OR INABILITY TO USE
THE FONT SOFTWARE OR FROM OTHER DEALINGS IN THE FONT SOFTWARE.
```

### Overpass

- File: `editor/fonts/Overpass.ttf`, unchanged, built into the program
- Upstream: https://github.com/RedHatOfficial/Overpass
- Licence: SIL Open Font License 1.1, with the same words as for Arimo

```
Copyright 2021 The Overpass Project Authors (https://github.com/RedHatOfficial/Overpass)
```

### Londrina Solid

- File: `editor/fonts/LondrinaSolid-Black.ttf`, unchanged, built into the program
- Upstream: https://github.com/marcelommp/Londrina-Typeface
- Licence: SIL Open Font License 1.1, with the same words as for Arimo

```
Copyright 2011 The Londrina Solid Authors (https://github.com/marcelommp/Londrina-Typeface), with Reserved Font Name "Londrina Solid”
```

### B612

- Files: `editor/fonts/B612-Regular.ttf` and `editor/fonts/B612-Bold.ttf`, unchanged, built into the program
- Upstream: https://github.com/polarsys/b612
- Licence: SIL Open Font License 1.1, with the same words as for Arimo

```
Copyright 2012 The B612 Project Authors (https://github.com/polarsys/b612)
```

### DejaVu Sans Mono

- File: `editor/fonts/DejaVuSansMono.ttf`, version 2.37, unchanged, built into the program
- Upstream: https://dejavu-fonts.github.io
- Licence: the one in the file itself

```
Fonts are (c) Bitstream (see below). DejaVu changes are in public domain.

Bitstream Vera Fonts Copyright
------------------------------

Copyright (c) 2003 by Bitstream, Inc. All Rights Reserved. Bitstream Vera is a trademark of Bitstream, Inc.

Permission is hereby granted, free of charge, to any person obtaining a copy of the fonts accompanying this license ("Fonts") and associated documentation files (the "Font Software"), to reproduce and distribute the Font Software, including without limitation the rights to use, copy, merge, publish, distribute, and/or sell copies of the Font Software, and to permit persons to whom the Font Software is furnished to do so, subject to the following conditions:

The above copyright and trademark notices and this permission notice shall be included in all copies of one or more of the Font Software typefaces.

The Font Software may be modified, altered, or added to, and in particular the designs of glyphs or characters in the Fonts may be modified and additional glyphs or  or characters may be added to the Fonts, only if the fonts are renamed to names not containing either the words "Bitstream" or the word "Vera".

This License becomes null and void to the extent applicable to Fonts or Font Software that has been modified and is distributed under the "Bitstream Vera" names.

The Font Software may be sold as part of a larger software package but no copy of one or more of the Font Software typefaces may be sold by itself.

THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL BITSTREAM OR THE GNOME FOUNDATION BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, INCLUDING ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL DAMAGES, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM OTHER DEALINGS IN THE FONT SOFTWARE.

Except as contained in this notice, the names of Gnome, the Gnome Foundation, and Bitstream Inc., shall not be used in advertising or otherwise to promote the sale, use or other dealings in this Font Software without prior written authorization from the Gnome Foundation or Bitstream Inc., respectively. For further information, contact: fonts at gnome dot org.
```

## zlightmap

- Code: `rust/nxmap/src/zlight.rs`, written anew in Rust after the source of zlightmap and written notes about the light program Mutantleg used before it. No file of either is in Nextural.
- Used by: `nxmap`, `nxrun`, `nextural-mcp`, `nextural-publish` and Quarry, for maps with `"lighting": "zlightmap"`

The light follows zlightmap by Mutantleg, used with his permission.

## Runtime libraries

- **GCC runtime.** The Windows programs, `nextural-check`, Foehn and Quarry link parts of libstdc++ and libgcc statically. Both are covered by the GCC Runtime Library Exception, which allows this without changing the licence of Nextural.
- **MinGW-w64.** The Windows programs link its start-up code and import libraries. Copyright (c) 2009-2016 the mingw-w64 project. They are in the public domain or under permissive licences, the Zope Public License 2.1 for most of it: https://github.com/mingw-w64/mingw-w64/blob/master/COPYING.MinGW-w64-runtime/COPYING.MinGW-w64-runtime.txt
- **Rust standard library 1.98.0.** The loader, `nextural-check`, `nxmap`, `nextural-mcp`, `nextural-publish` and Quarry link it statically. It is used under the MIT licence, whose permission text is the one quoted above for Luau. Copyright (c) The Rust Project Contributors. https://github.com/rust-lang/rust
- **GNU C Library 2.39.** The Linux programs `nxmap`, `nextural-mcp` and `nextural-check` link it statically, so that they start on any distribution. It is under the GNU Lesser General Public License 2.1 or later: https://www.gnu.org/licenses/old-licenses/lgpl-2.1.html. Its source is at https://ftp.gnu.org/gnu/glibc/ and in the source package `glibc` of Ubuntu 24.04. To use another version of it, build the programs again from the source of this release as [building from source](https://github.com/AtmospheresDream/Nextural/blob/main/docs/building.md) says. Foehn and Quarry use the C library of your system.
