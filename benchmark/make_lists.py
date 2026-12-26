"""Writes made-up donor and volunteer lists with known answers to benchmark/data. Nobody in them is real."""
import csv, pathlib, random, sys
DATA=pathlib.Path(__file__).resolve().parent/"data"
F="James Mary Robert Patricia John Jennifer Michael Linda William Elizabeth David Barbara Richard Susan Joseph Jessica Thomas Sarah Daniel Karen Matthew Nancy Anthony Lisa Mark Betty Steven Sandra Andrew Ashley Joshua Emily Kenneth Donna Kevin Michelle Brian Carol Edward Amanda Kai Leilani Keoni Malia Hiroshi Yuki Carlos Maria Jose Ana Wei Mei Priya Arjun Fatima Omar Chloe Noah Olivia Liam".split()
L="Smith Johnson Williams Brown Jones Garcia Miller Davis Rodriguez Martinez Hernandez Lopez Gonzalez Wilson Anderson Thomas Taylor Moore Jackson Martin Lee Perez Thompson White Harris Sanchez Clark Ramirez Lewis Robinson Walker Young Allen King Wright Scott Torres Nguyen Hill Flores Kealoha Nakamura Tanaka Kim Park Chen Wong Patel Singh Santos Reyes Cruz Kahale Akana Silva Medeiros Yamamoto Okafor Haddad Novak Schmidt Larsen Dubois Rossi".split()
NICK=dict(James="Jim",Robert="Bob",Patricia="Pat",John="Jack",Jennifer="Jen",Michael="Mike",William="Bill",Elizabeth="Liz",David="Dave",Barbara="Barb",Richard="Rick",Susan="Sue",Joseph="Joe",Jessica="Jess",Thomas="Tom",Daniel="Dan",Matthew="Matt",Anthony="Tony",Steven="Steve",Andrew="Andy",Joshua="Josh",Kenneth="Ken",Edward="Ed",Michelle="Shelly")
S="Oak Maple Main Kahekili Lower Beach Hana Church Vineyard Market Pine Cedar Lake Hill Park River Sunset Wells Central Mill".split()
T=[("Street","St"),("Avenue","Ave"),("Road","Rd"),("Drive","Dr"),("Lane","Ln")]
def typo(s,r):
    if len(s)<4: return s
    i=r.randrange(1,len(s)-1); k=r.random()
    return s[:i]+s[i+1]+s[i]+s[i+2:] if k<.4 else s[:i]+s[i+1:] if k<.7 else s[:i]+s[i]+s[i:]
def person(r,home=None,last=None):
    f=r.choice(F); l=last or r.choice(L); t=r.choice(T)
    h=home or dict(addr=(r.randrange(1,2500),r.choice(S),t),phone="808%07d"%r.randrange(2000000,9999999))
    n=r.randrange(1,99)
    return dict(f=f,l=l,email=f"{f}.{l}{n}@{r.choice(['gmail.com','yahoo.com','example.org'])}".lower(),alt=f"{f[0]}{l}{r.randrange(100,999)}@example.net".lower(),h=h)
def row(p,r,mess):
    f,l=p["f"],p["l"]; e=p["email"]; ph=p["h"]["phone"]; a,b,(full,ab)=p["h"]["addr"]
    ad=f"{a} {b} {full}"
    if mess:
        if f in NICK and r.random()<.35: f=NICK[f]
        elif r.random()<.12: f=typo(f,r)
        if r.random()<.1: l=typo(l,r)
        if r.random()<.25: e=p["alt"]
        elif r.random()<.05: e=typo(e,r)
        if r.random()<.5: ad=f"{a} {b} {ab}"
        if r.random()<.12: ad=f"{r.randrange(1,2500)} {r.choice(S)} {r.choice(T)[1]}"
        if r.random()<.12: ph="808%07d"%r.randrange(2000000,9999999)
        if r.random()<.2: f,l=f.upper(),l.upper()
    if r.random()<.2: e=""
    if r.random()<.3: ph=""
    if r.random()<.15: ad=""
    if ph and r.random()<.5: ph=f"({ph[:3]}) {ph[3:6]}-{ph[6:]}"
    return [f,l,e,ph,ad]
def make(n,seed):
    r=random.Random(seed); P=[]
    while len(P)<n:
        p=person(r); P.append(p)
        if r.random()<.25: P.append(person(r,p["h"],p["l"]))   # household trap
    A=[];B=[]
    for i,p in enumerate(P):
        k=r.random()
        if k<.65: A.append([i]+row(p,r,False))
        if k>.4: B.append([i]+row(p,r,True))
        if k<.65 and r.random()<.06: A.append([i]+row(p,r,True)) # dup inside list
    r.shuffle(A); r.shuffle(B); return A,B
if __name__=="__main__":
    DATA.mkdir(exist_ok=True)
    for n in map(int,sys.argv[1:]):
        for seed in (1,2,3):
            for name,rows in zip("AB",make(n,seed)):
                with open(DATA/f"{n}_{seed}_{name}.csv","w",newline="") as f:
                    w=csv.writer(f); w.writerow("truth first last email phone address".split()); w.writerows(rows)
