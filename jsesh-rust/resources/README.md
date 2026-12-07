# Vendored data files

These files are copied from the Java `jsesh` module so that the Rust crate no
longer reads the Java source tree at compile time (`include_str!`).

| File | Original location |
|---|---|
| `jsesh/model/unicode/mdc2unicode.txt` | `jsesh/src/main/resources/jsesh/model/unicode/mdc2unicode.txt` |
| `jsesh/model/unicode/namemdc.csv` | `jsesh/src/main/resources/jsesh/model/unicode/namemdc.csv` |
| `jsesh/model/unicode/namemdc-status.csv` | `jsesh/src/main/resources/jsesh/model/unicode/namemdc-status.csv` |
| `jsesh/model/unicode/rotation-variants.txt` | `jsesh/src/main/resources/jsesh/model/unicode/rotation-variants.txt` |
| `jsesh/glyphs/resources/signs_description.xml` | `jsesh/src/main/resources/jsesh/glyphs/resources/signs_description.xml` |
| `jsesh/labels/labels*.properties` | `jseshLabels/src/main/resources/jsesh/resources/labels*.properties` |

To refresh them after a change in the Java sources:

```bash
cp jsesh/src/main/resources/jsesh/model/unicode/{mdc2unicode.txt,namemdc.csv,namemdc-status.csv,rotation-variants.txt} \
   jsesh-rust/resources/jsesh/model/unicode/
cp jsesh/src/main/resources/jsesh/glyphs/resources/signs_description.xml \
   jsesh-rust/resources/jsesh/glyphs/resources/
cp jseshLabels/src/main/resources/jsesh/resources/labels*.properties \
   jsesh-rust/resources/jsesh/labels/
```
