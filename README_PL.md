# V07 Trace Canonicalizer

[![testy](https://github.com/Proszeopomoc/v07-trace-canonicalizer/actions/workflows/tests.yml/badge.svg)](https://github.com/Proszeopomoc/v07-trace-canonicalizer/actions/workflows/tests.yml)

V07 analizuje wielospanowe ślady wykonania jako procesy częściowo uporządkowane.
Oddziela obowiązkowe zależności od legalnych zmian kolejności, tworzy
jednoznaczne podpisy kanoniczne, grupuje równoważne wykonania i może zachować
oryginalny strumień bajtów w kontenerze `.v07t`.

**Stan repozytorium:** referencyjna implementacja Python `v0.1.0`. Docelowa
wersja użytkowa ma powstać w Rust. Python pozostaje wzorcem semantyki reguł
kanonizacji.

## Do czego służy V07

Najlepiej pasuje do:

- trace'ów agentów AI i systemów wieloagentowych;
- logów workflow i orkiestracji;
- rozproszonych trace'ów z wieloma spanami na `trace_id`;
- grupowania równoważnych wykonań;
- porównywania wersji agenta lub procesu;
- wykrywania nietypowych, brakujących, dodatkowych albo niepotrzebnie
  serializowanych kroków.

V07 nie jest przeznaczone dla płaskich danych z jednym spanem na trace. Nie jest
pozycjonowane jako uniwersalny kompresor. Główną wartością jest normalizacja i
analiza zachowania przy współbieżności.

V07 oraz G123 pozostają osobnymi produktami. Stały pipeline V07 → G123 nie jest
częścią repozytorium, dopóki sprawdzony router nie wykaże korzyści obu etapów dla
konkretnego zbioru.

## Uruchomienie obecnej wersji na Windows

```powershell
Set-ExecutionPolicy -Scope Process Bypass -Force
.\START_WINDOWS.ps1
.\RUN_V07TRACE.cmd selftest
.\RUN_V07TRACE.cmd analyze .\examples\traces.csv --structural-cols name,status
.\RUN_V07TRACE.cmd cluster .\examples\traces.csv .\clusters.csv --structural-cols name,status
.\RUN_V07TRACE.cmd compare .\examples\traces.csv T1 T2 --structural-cols name,status
.\RUN_V07TRACE.cmd pack .\examples\traces.csv .\traces.v07t --structural-cols name,status
.\RUN_V07TRACE.cmd unpack .\traces.v07t .\traces.restored.csv
```

## Co potwierdzają dotychczasowe testy

- referencyjny byte-exact roundtrip działa;
- różnie ułożone, ale strukturalnie równoważne przykładowe trace'y mogą dostać
  ten sam podpis kanoniczny;
- sidecar V07 wygrał z kodem Lehmera w 5 z 9 przypadków testowych, najlepiej o
  5,5244%;
- kompletny pipeline V07+G123 wygrał 0 z 9 przypadków ze wszystkimi
  kandydatami.

Dlatego V07 publikujemy jako kanonizator i analizator trace'ów, a nie jako
uniwersalną deklarację kompresyjną.

## Granica bezpieczeństwa semantycznego

Wspólny fingerprint oznacza równoważność w ramach wybranych kolumn strukturalnych
i modelu zależności. Nie dowodzi identycznej semantyki biznesowej.

V07 może przestawiać wyłącznie operacje, których niezależność wynika z modelu.
Prawdziwy wyścig zmieniający zachowanie nie może zostać usunięty przez
kanonizację.

## Docelowa migracja do Rust

Końcowy użytkownik ma pobierać `v07trace.exe`, bez Pythona. Kolejność migracji:

1. zamrożenie modelu trace i niezmienników kanonizacji;
2. publikacja pozytywnych i negatywnych wektorów testowych;
3. importer i walidacja DAG w Rust;
4. deterministyczne etykiety i sortowanie topologiczne;
5. identyczne fingerprinty Python↔Rust;
6. sidecar V07 i roundtripy między językami;
7. binaria Windows/Linux przez GitHub Releases.

Szczegóły: [`docs/RUST_PORT_PLAN.md`](docs/RUST_PORT_PLAN.md),
[`docs/MODEL.md`](docs/MODEL.md), [`ROADMAP.md`](ROADMAP.md).

## Licencja

Obecnie obowiązuje licencja ewaluacyjna. Prywatne testowanie i badania są
możliwe zgodnie z jej warunkami. Użycie komercyjne i redystrybucja wymagają
osobnej zgody do czasu wyboru finalnej licencji przez właściciela projektu.

<!-- G123-V07-LICENSE-V01:START -->
## Licencja, cytowanie i współpraca

V07 Trace Canonicalizer jest udostępniany na licencji **MIT**. Kod można
używać, modyfikować, rozpowszechniać i integrować komercyjnie zgodnie z
warunkami pliku [`LICENSE`](LICENSE).

Nazwa i identyfikacja projektu nie są objęte zgodą na użycie sugerujące
oficjalne poparcie lub powiązanie. Szczegóły: [`TRADEMARKS.md`](TRADEMARKS.md).

Sposób cytowania opisuje [`CITATION.cff`](CITATION.cff), a zasady współpracy,
niezależnych benchmarków i integracji: [`COLLABORATION.md`](COLLABORATION.md).
<!-- G123-V07-LICENSE-V01:END -->
