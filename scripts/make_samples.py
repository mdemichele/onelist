"""Writes the two sample lists. Everyone is invented; emails and phones use reserved ranges."""
import csv, random
r = random.Random(8)
F = "James Maria Robert Leilani Michael Susan Kai Jennifer David Yuki William Fatima Thomas Priya Daniel Malia Matthew Ana Anthony Elizabeth Omar Chloe Joseph Mei Kenneth Patricia Carlos Barbara Noah Katherine".split()
L = "Kealoha Nakamura Garcia Miller Okafor Nguyen Reyes Haddad Schmidt Akana Wilson Patel Medeiros Larsen Tanaka Brooks Dubois Silva Novak Carter Kahale Rossi Bennett Cruz Walker Ito Morgan Santos Foster Lund".split()
NICK = dict(James="Jim", Robert="Bob", Michael="Mike", Susan="Sue", Jennifer="Jen", David="Dave", William="Bill", Thomas="Tom", Daniel="Dan", Matthew="Matt", Anthony="Tony", Elizabeth="Liz", Joseph="Joe", Kenneth="Ken", Patricia="Pat", Barbara="Barb", Katherine="Kate")
S = "Oak Maple Church Vineyard Market Pine Lake Hill River Sunset Mill Orchard".split()
T = [("Street", "St"), ("Avenue", "Ave"), ("Road", "Rd"), ("Drive", "Dr")]
def swap(s):
    i = r.randrange(1, len(s) - 2); return s[:i] + s[i + 1] + s[i] + s[i + 2:]
people, used = [], set()
while len(people) < 84:
    f, l = r.choice(F), r.choice(L)
    if (f, l) in used: continue
    used.add((f, l)); n = len(people)
    p = dict(f=f, l=l, e=f"{f}.{l}@example.org".lower(), e2=f"{f[0]}{l}@example.net".lower(), ph=(r.choice(["808", "541", "503", "206"]), f"555-01{n:02d}"), a=(r.randrange(10, 990), r.choice(S), r.choice(T)), town=r.choice(["Wailuku", "Kahului", "Pāʻia", "Makawao"]))
    if n and r.random() < .16:                      # lives with the previous person
        q = people[-1]; p.update(l=q["l"], ph=q["ph"], a=q["a"], town=q["town"], e=f"{f}.{q['l']}@example.org".lower())
    people.append(p)
A, B = [], []
def donor(p): return [p["f"], p["l"], p["e"] if r.random() < .85 else "", f"({p['ph'][0]}) {p['ph'][1]}" if r.random() < .8 else "", f"{p['a'][0]} {p['a'][1]} {p['a'][2][0]}", p["town"], f"${r.choice([25, 50, 100, 250])}"]
def vol(p):
    f, l, e, ph, a = p["f"], p["l"], p["e"], "".join(p["ph"]).replace("-", ""), f"{p['a'][0]} {p['a'][1]} {p['a'][2][1]}."
    if f in NICK and r.random() < .5: f = NICK[f]
    elif r.random() < .15: f = swap(f) if len(f) > 4 else f
    if r.random() < .1: l = swap(l)
    if r.random() < .3: e = p["e2"]
    if r.random() < .25: ph = ""
    if r.random() < .3: a = ""
    if r.random() < .2: e = ""
    n = f"{l}, {f}" if r.random() < .25 else f"{f} {l}"
    return [n.upper() if r.random() < .15 else n, e, ph, a, r.choice(["Saturday", "Weekdays", "Events only"])]
for p in people:
    k = r.random()
    if k < .68: A.append(donor(p))
    if k > .36: B.append(vol(p))
    if k < .05: A.append(donor(p))
r.shuffle(A); r.shuffle(B)
for name, head, rows in (("donors", "First Name,Last Name,Email,Phone,Address,City,Last Gift", A), ("volunteers", "Name,E-mail,Mobile,Street,Availability", B)):
    with open(f"site/sample/{name}.csv", "w", newline="", encoding="utf-8") as f:
        w = csv.writer(f); w.writerow(head.split(",")); w.writerows(rows)
    print(name, len(rows))
