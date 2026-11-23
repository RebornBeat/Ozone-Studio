#!/bin/bash
# sequential, paced harvest over many languages (one at a time: the Commons API is rate limited)
cd "$(dirname "$0")"
while IFS='|' read -r lang cat; do
  python3 harvest_commons.py "$lang" "$cat" 30 >> ~/ozone-data/quarantine/commons/harvest.log 2>&1
done <<'L'
es|Category:Spoken Spanish Wikipedia
fr|Category:Spoken French Wikipedia
de|Category:Spoken German Wikipedia
ru|Category:Spoken Russian Wikipedia
pt|Category:Spoken Portuguese Wikipedia
zh|Category:Spoken Chinese Wikipedia
ar|Category:Spoken Arabic Wikipedia
en|Category:Spoken English Wikipedia
it|Category:Spoken Italian Wikipedia
pl|Category:Spoken Polish Wikipedia
nl|Category:Spoken Dutch Wikipedia
sv|Category:Spoken Swedish Wikipedia
tr|Category:Spoken Turkish Wikipedia
ko|Category:Spoken Korean Wikipedia
fa|Category:Spoken Persian Wikipedia
he|Category:Spoken Hebrew Wikipedia
hi|Category:Spoken Hindi Wikipedia
ja|Category:Spoken Japanese Wikipedia
L
echo ALLDONE >> ~/ozone-data/quarantine/commons/harvest.log
