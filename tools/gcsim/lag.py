"""Ротация из кругов → gcsl, где перед каждым действием случайная задержка 0–10 кадров: для сверки с gcsim.

    python tools/gcsim/lag.py ротация.txt выход.txt [постоянная_задержка] [-end кадров]

`-end` — задержка после последнего действия; её печатает `score`.
"""
import re,sys
def conv(src,a=0,b=10,const=None):
    head,body=src.split("active ",1); act,body=body.split(";",1); cur=act.strip()
    D=f"delay({const});" if const is not None else f"delay({a}+rand()*{b-a+1});"
    names={"tsaritsa":"anastasya","yae":"yaemiko"}; cur=names.get(cur,cur); out=[]
    body="\n".join(l.split('#')[0] for l in body.splitlines())
    def one(cmd):
        nonlocal cur
        w,r=cmd.split(" ",1); w=names.get(w,w)
        for x in r.split(","):
            x=x.strip(); n,_,k=x.partition(":")
            for _ in range(int(k) if k else 1):
                if cur is None: out.append(f"if .{w}.onfield == 0 {{ {D} {w} swap; }}"); cur=w
                if w!=cur: out.append(f"{D} {w} swap;"); cur=w
                out.append(f"{D} {w} {n};")
    for m in re.finditer(r"if \.(\w+)\.(\w+)\.ready \{([^}]*)\}|([^;{}]+);",body):
        if m[1]:
            # герой уже на поле: условие не меняет, кто на нём
            s=len(out); c=cur
            for q in filter(None,(q.strip() for q in m[3].split(";"))): one(q)
            t=out[s:]; del out[s:]; cur=c if cur==c else None
            out.append(f"if .{m[1]}.{m[2]}.ready {{ "+" ".join(t)+" }")
        elif m[4].strip(): one(m[4].strip())
    head=head.replace("interval=600,601","interval=480,720")
    return head+f"active {act};\n"+"\n".join(out)+"\n"
if __name__=="__main__":
    end=0
    if "-end" in sys.argv: i=sys.argv.index("-end"); end=int(sys.argv[i+1]); del sys.argv[i:i+2]
    c=sys.argv[3] if len(sys.argv)>3 else None
    open(sys.argv[2],"w",encoding="utf8",newline="\n").write(conv(open(sys.argv[1],encoding="utf8").read(),const=c)+(f"wait({end});\n" if end else ""))
