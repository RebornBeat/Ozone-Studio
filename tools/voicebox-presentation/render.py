import json,subprocess,base64,sys
def render(text, params, out):
    inp={"action":"Speak","text":text,"voice":"avb","speed":1.0,"play_locally":False,"profile_params":params}
    r=subprocess.run(["./target/pipelines/release/voice","--input",json.dumps(inp)],capture_output=True,text=True,timeout=300)
    j=json.loads(r.stdout.strip().splitlines()[-1])
    open(out,"wb").write(base64.b64decode(j["audio_base64"])); return j.get("success")
if __name__=="__main__":
    pass
