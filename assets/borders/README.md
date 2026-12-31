# Country borders

`countries_110m.bin` holds the outer rings of every country in Natural Earth's
1:110m Admin 0 countries (public domain, https://www.naturalearthdata.com/),
coordinates rounded to 0.01 degrees. Arnis reads it to pick a country's road sign
style (`src/country.rs`).

Format, little-endian: `CTRY`, u16 country count; per country two ASCII bytes
(ISO 3166-1 alpha-2), u16 ring count; per ring u16 point count, then per point
i16 longitude and i16 latitude in hundredths of a degree.

`countries_50m.bin` holds the outlines of Natural Earth's 1:50m countries, small islands and
territories with them, thinned to 0.01 degrees by `tools/borders.py`. `country::of_place` reads it
for everything that goes by country with `--regional-style on`. The smallest country stands first.

Format, little-endian: `CTR2`, u16 country count; per country two ASCII bytes, u16 ring count; per
ring i16 longitude and i16 latitude of its first point in hundredths of a degree, u16 step count,
then per step two signed bytes, the way to the next point.
