# Versions

`0.1.0` is the first release, and the shape is meant to hold. A `0.1.x`
release adds; it does not change what is already here.

`Command` grows when an editor learns a verb; `Code` grows when a terminal
invents a key; `Key` grows when a terminal reports a modifier this crate has not
met. All three are `#[non_exhaustive]`, so a host writes one `_` arm once and a
new one arrives without a new release of the host.

A change that cannot be an addition is `0.2.0`, and its notes say the one line
a host edits.
