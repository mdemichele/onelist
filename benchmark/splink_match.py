"""The same matching job done with Splink. Runs in normal Python and in the browser through Pyodide."""
import csv, re, time, logging
import pyarrow as pa
from splink import Linker, SettingsCreator, block_on
import splink.comparison_library as cl, splink.comparison_level_library as cll
from splink.internals.duckdb.database_api import DuckDBAPI
ABB={"street":"st","avenue":"ave","road":"rd","drive":"dr","lane":"ln"}
def clean(r):
    t=lambda s:re.sub(r"\s+"," ",s.strip().lower()) or None
    d=dict(first=t(r["first"]),last=t(r["last"]),email=t(r["email"]),phone=re.sub(r"\D","",r["phone"])[-10:] or None)
    d["first"]=NICK.get(d["first"],d["first"])
    a=t(r["address"]); d["address"]=" ".join(ABB.get(w,w) for w in a.split()) if a else None
    return d
def load(*paths):
    out=[]
    for p in paths:
        for r in csv.DictReader(open(p,newline="")):
            out.append(dict(clean(r),unique_id=len(out),truth=int(r["truth"]),src=p[-5]))
    return out
# canonical nickname -> compare "bob" and "robert" as equal. Prototype-sized list; swap in a full public one later.
NICK=dict(p.split(":") for p in "jim:james bob:robert rob:robert pat:patricia jack:john jen:jennifer mike:michael bill:william will:william liz:elizabeth beth:elizabeth dave:david barb:barbara rick:richard dick:richard sue:susan joe:joseph jess:jessica tom:thomas dan:daniel matt:matthew tony:anthony steve:steven andy:andrew josh:joshua ken:kenneth ed:edward shelly:michelle kate:katherine kathy:katherine chris:christopher alex:alexander sam:samuel ben:benjamin nick:nicholas greg:gregory".split())
RULES=[block_on("email"),block_on("phone"),block_on("address"),block_on("last","substr(first,1,1)"),block_on("first","substr(last,1,2)")]
def lev(col,levels,ms):
    # fixed "m" = how often TRUE matches land at each level; u is learned from the file
    ls=[cll.NullLevel(col)]+[l.configure(m_probability=m) for l,m in zip(levels+[cll.ElseLevel()],ms)]
    return cl.CustomComparison(output_column_name=col,comparison_levels=ls)
def comps(fixed):
    if not fixed: return [cl.JaroWinklerAtThresholds("first",[.9,.8]),cl.JaroWinklerAtThresholds("last",[.92]),cl.JaroWinklerAtThresholds("email",[.95]),cl.ExactMatch("phone"),cl.JaroWinklerAtThresholds("address",[.95])]
    J=cll.JaroWinklerLevel; E=cll.ExactMatchLevel
    return [lev("first",[E("first"),J("first",.9),J("first",.8)],[.65,.12,.08,.15]),lev("last",[E("last"),J("last",.92)],[.88,.08,.04]),
      lev("email",[E("email"),J("email",.95)],[.7,.05,.25]),lev("phone",[E("phone")],[.85,.15]),lev("address",[E("address"),J("address",.95)],[.8,.05,.15])]
def run(rows,mode="fixed"):
    logging.getLogger("splink").setLevel(logging.ERROR); T={}; t=time.time()
    cols=["unique_id","first","last","email","phone","address"]
    db=DuckDBAPI(); df=db.register(pa.table({c:[r[c] for r in rows] for c in cols}))
    n=len(rows); fixed=mode=="fixed"
    s=SettingsCreator(link_type="dedupe_only",comparisons=comps(fixed),blocking_rules_to_generate_predictions=RULES,retain_intermediate_calculation_columns=True,
        probability_two_random_records_match=min(.1,.35/n))
    lk=Linker(df,s,log_level=None)
    lk.training.estimate_u_using_random_sampling(max_pairs=1e6)
    if not fixed:
        lk.training.estimate_probability_two_random_records_match([block_on("email"),block_on("first","last","phone")],recall=.6)
        for b in (block_on("email"),block_on("last","substr(first,1,1)")): lk.training.estimate_parameters_using_expectation_maximisation(b)
    T["train"]=round(time.time()-t,2)
    res=lk.inference.predict(threshold_match_probability=.01).as_record_list(); T["total"]=round(time.time()-t,2)
    return res,T
def bucket(x,th=.9):
    """merge | review | ignore. Shared home + clearly different first name is never auto-merged."""
    p=x["match_probability"]
    if x["gamma_first"]==0 and x["gamma_email"]<1: return "ignore" if p<.5 else "household"
    return "merge" if p>=th else "review" if p>=.05 else "ignore"
