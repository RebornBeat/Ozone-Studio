import json,urllib.request,urllib.parse,sys
UA={"User-Agent":"ozone-research/1.0"}
def api(**p):
    p["format"]="json"; u="https://commons.wikimedia.org/w/api.php?"+urllib.parse.urlencode(p)
    return json.load(urllib.request.urlopen(urllib.request.Request(u,headers=UA),timeout=40))
def members(cat,limit=500):
    r=api(action="query",list="categorymembers",cmtitle=cat,cmtype="file",cmlimit=limit)
    return [m["title"] for m in r.get("query",{}).get("categorymembers",[])]
def info(title):
    r=api(action="query",titles=title,prop="imageinfo",iiprop="url|size|sha1|mime|extmetadata")
    for pg in r["query"]["pages"].values():
        ii=pg.get("imageinfo",[{}])[0]; em=ii.get("extmetadata",{})
        return {"title":title,"url":ii.get("url"),"size":ii.get("size"),"sha1":ii.get("sha1"),"mime":ii.get("mime"),"license":em.get("LicenseShortName",{}).get("value"),"artist":em.get("Artist",{}).get("value","")[:60]}
if __name__=="__main__":
    for cat in sys.argv[1:]:
        try:
            m=members(cat); print(cat,len(m),m[:2])
        except Exception as e: print(cat,"ERR",e)
