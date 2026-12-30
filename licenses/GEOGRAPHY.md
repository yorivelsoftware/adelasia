# Geographic data

The city catalog in `cities.jsonl` is derived from [GeoNames](https://www.geonames.org/export/) and distributed under [Creative Commons Attribution 4.0](https://creativecommons.org/licenses/by/4.0/). The IT and cities15000 extracts were filtered, sorted by population and enriched with Italian country names and province abbreviations. This license applies to the geographic data separately from the source code.

The coastlines, land mask and supplementary place catalog are derived from public domain [Natural Earth](https://www.naturalearthdata.com/) data. The land mask uses the 1:50m Land polygons.

To regenerate the catalog and mask, download [IT.zip](https://download.geonames.org/export/dump/IT.zip), [cities15000.zip](https://download.geonames.org/export/dump/cities15000.zip) and [land.zip](https://naturalearth.s3.amazonaws.com/50m_physical/ne_50m_land.zip) into one directory. From the project root, run `python3 scripts/geography.py path/to/directory`.
