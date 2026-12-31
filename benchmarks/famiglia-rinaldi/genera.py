"""Generate a fictional, deterministic Italian GEDCOM 7 benchmark."""
from pathlib import Path
from random import Random

rng = Random(1552)
towns = ["Orvieto, Terni, Italia", "Bagnoregio, Viterbo, Italia",
         "Todi, Perugia, Italia", "Bolsena, Viterbo, Italia",
         "Viterbo, Italia", "Perugia, Italia", "Roma, Italia"]
names = {
    "M": "Giovanni Pietro Antonio Bartolomeo Francesco Domenico Giuseppe Carlo Luigi Paolo Alessandro".split(),
    "F": "Maria Anna Caterina Lucia Agnese Francesca Teresa Rosa Elena Chiara Laura".split(),
}
surnames = "Rinaldi Moretti Bellini Serra Mancini Benedetti Giuliani Santi Fabri Lattanzi Rosi Ricci Valentini Mariani Fontana Costa".split()
months = "JAN FEB MAR APR MAY JUN JUL AUG SEP OCT NOV DEC".split()
people, families = [], []


def date(year):
    return f"{rng.randint(1, 28)} {rng.choice(months)} {year}"


def person(year, sex, surname, town, death_after=0):
    given = rng.choice(names[sex])
    end = max(year + rng.randint(55, 88), death_after)
    residence = rng.choice(towns) if rng.random() < 0.28 else town
    occupation = rng.choice(
        ["Agricoltura", "Tessitura", "Commercio al mercato", "Lavorazione della ceramica"]
        if year < 1850 else
        ["Insegnamento", "Commercio", "Servizio postale", "Sartoria", "Artigianato"]
    )
    people.append(dict(year=year, sex=sex, surname=surname, town=town, residence=residence,
                       given=given, birth=date(year), death=date(end) if end < 2026 else None,
                       job=occupation, parent=None, union=None))
    return len(people)


def family(a, b, year, children):
    first, second = people[a-1], people[b-1]
    father, mother = (a, b) if first["sex"] == "M" else (b, a)
    town = first["residence"]
    people[a-1]["union"] = people[b-1]["union"] = len(families) + 1
    families.append((father, mother, date(year), town, children))
    for child in children:
        people[child-1]["parent"] = len(families)


founder = person(1552, "M", "Rinaldi", towns[0])
spouse = person(1556, "F", "Santi", towns[1])
founders_children = [person(year, sex, "Rinaldi", towns[0])
                     for year, sex in [(1580, "F"), (1582, "M"), (1585, "M"), (1588, "F")]]
family(founder, spouse, 1577, founders_children)
active = founders_children
for generation in range(1, 16):
    children_to_follow = []
    for a in active:
        p = people[a-1]
        marriage = p["year"] + rng.randint(20, 25)
        sex = "M" if p["sex"] == "F" else "F"
        b = person(marriage - rng.randint(20, 25), sex, rng.choice(surnames[1:]),
                   rng.choice(towns[:5]))
        father = p if p["sex"] == "M" else people[b-1]
        children = [person(marriage + birth_gap, rng.choice(("F", "M")),
                           father["surname"], p["residence"])
                    for birth_gap in sorted(rng.sample(range(1, 10), rng.randint(2, 4)))]
        family(a, b, marriage, children)
        children_to_follow.extend(children)
    active = rng.sample(children_to_follow, min(len(children_to_follow), 19))
    if len(people) >= 985:
        break

assert 970 <= len(people) <= 1075, len(people)
assert max(p["year"] for p in people) <= 2026
lines = ["0 HEAD", "1 GEDC", "2 VERS 7.0", "1 SOUR ADELASIA-BENCHMARK",
         "2 NAME Dataset sintetico Rinaldi", "1 LANG it"]
for index, p in enumerate(people, 1):
    century = p["year"] // 100 + 1
    lines += [f"0 @I{index}@ INDI", f"1 NAME {p['given']} /{p['surname']}/",
              f"2 GIVN {p['given']}", f"2 SURN {p['surname']}", f"1 SEX {p['sex']}",
              "1 BIRT", f"2 DATE {p['birth']}", f"2 PLAC {p['town']}",
              f"2 SOUR @S{century}@", f"3 PAGE Nascite, scheda {index}"]
    if p["year"] + 18 <= 2026:
        lines += [f"1 OCCU {p['job']}", f"2 DATE {p['year'] + 18}",
                  f"2 PLAC {p['residence']}", "1 RESI", f"2 DATE {p['year'] + 18}",
                  f"2 PLAC {p['residence']}"]
    if p["death"]:
        lines += ["1 DEAT", f"2 DATE {p['death']}", f"2 PLAC {p['residence']}",
                  f"2 SOUR @S{century}@", f"3 PAGE Decessi, scheda {index}"]
    if p["parent"]:
        lines += [f"1 FAMC @F{p['parent']}@", "2 PEDI BIRTH"]
    if p["union"]:
        lines += [f"1 FAMS @F{p['union']}@"]
    lines += ["1 NOTE Persona immaginaria. Date e fonti generate per un benchmark."]
for index, (father, mother, marriage, town, children) in enumerate(families, 1):
    century = people[father-1]["year"] // 100 + 1
    lines += [f"0 @F{index}@ FAM", f"1 HUSB @I{father}@", f"1 WIFE @I{mother}@"]
    lines += [f"1 CHIL @I{child}@" for child in children]
    lines += ["1 MARR", f"2 DATE {marriage}", f"2 PLAC {town}",
              f"2 SOUR @S{century}@", f"3 PAGE Unioni, scheda {index}"]
for century in sorted({p["year"] // 100 + 1 for p in people}):
    lines += [f"0 @S{century}@ SOUR", f"1 TITL Registro sintetico del secolo {century}",
              "1 AUTH Adelasia - dati dimostrativi", "1 NOTE Fonte inventata per il test."]
lines.append("0 TRLR")
path = Path(__file__).with_name("Rinaldi-1552.ged")
path.write_text("\n".join(lines) + "\n", encoding="utf-8")
print(f"{len(people)} persone, {len(families)} famiglie, {max(p['year'] for p in people)} ultima nascita")
