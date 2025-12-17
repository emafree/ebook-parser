# Quick Start Guide - EPUB Parser Completo

## Installazione e Build

```bash
cd /home/ema/emacal_rust/ebook-parser
cargo build --release
```

## Uso Base

### Analizza un singolo libro
```bash
./target/debug/ebook-parser -f "path/to/libro.epub"
```

### Analizza con output JSON dettagliato
```bash
./target/debug/ebook-parser -f "path/to/libro.epub" -d
```

I risultati saranno in:
- **Console:** Riepilogo (titolo, autore, numero storie)
- **output/*.json:** Dati completi in formato JSON
- **logs/*.log:** Log dettagliati di debug

### Analizza un'intera directory
```bash
./target/debug/ebook-parser -f "path/to/libri/" -r -d
```

## Esempio Output

### Console Output
```
file: altare a Mezzanotte, L' - Isaac Asimov.epub - rows: 150, time: 56.43ms
  title: L'altare a Mezzanotte
  author: Isaac Asimov
  filter_code: 0, mask_id: No match
  stories: 52
    [1] P.Anderson - BALLATA DI UN SATELLITE ARTIFICIALE
    [2] I. Asimov - QUANTO SI DIVERTIVANO
    [3] A. Bloch - GLI UOMINI SONO DIVERSI
    [4] A. Boucher - GLI AMBASCIATORI
    [5] F. Brown - L'ARMA
    ... and 47 more
```

### JSON Output (`output/libro.json`)
```json
{
  "name": "L'altare a Mezzanotte",
  "authors": ["Isaac Asimov"],
  "story_count": 52,
  "contents": [
    {
      "title": "BALLATA DI UN SATELLITE ARTIFICIALE",
      "author": "P.Anderson",
      "translator": ""
    },
    {
      "title": "QUANTO SI DIVERTIVANO",
      "author": "I. Asimov",
      "translator": ""
    }
    ...
  ]
}
```

## Cosa Viene Estratto

### Per TUTTI i libri:
- ✅ Titolo
- ✅ Autore/i
- ✅ Tipo libro (Novel, Anthology, Collection, Unknown)
- ✅ Numero di righe processate
- ✅ Tempo di elaborazione

### Per ANTOLOGIE e COLLEZIONI:
- ✅ Lista completa racconti/novelle
- ✅ Autore per ogni racconto
- ✅ Titolo per ogni racconto
- ✅ Traduttore (se presente nel file)

### Metadata Aggiuntivi (quando disponibili):
- ✅ Editore
- ✅ ISBN
- ✅ Anno pubblicazione
- ✅ Titolo originale
- ✅ Copertinista

## Test con Libri Forniti

### Antologia 52 racconti (Asimov)
```bash
./target/debug/ebook-parser \
  -f "./test_books/altare a Mezzanotte, L' - Isaac Asimov.epub" \
  -d
```

**Risultato atteso:** 52 racconti estratti con autori

### Collezione Montalbano (Camilleri)
```bash
./target/debug/ebook-parser \
  -f "./test_books/Un Mese Con Montalbano - Andrea Camilleri.epub" \
  -d
```

**Risultato atteso:** 32 storie estratte

### Batch - Tutti i test books
```bash
./target/debug/ebook-parser -f "./test_books/" -r -d
```

**Risultato atteso:** 9 libri processati, 325+ storie totali

## Caratteristiche Principali

### 1. Nessun Limite alle Antologie
❌ **Prima:** Max 60 righe (molti racconti persi)  
✅ **Ora:** Limite dinamico basato sul tipo libro
- Novel: 100 righe
- Anthology: ILLIMITATE
- Collection: 200 righe
- Unknown: 150 righe

### 2. Antologie Non Scartate
❌ **Prima:** Antologie scartate automaticamente  
✅ **Ora:** Tutte processate e analizzate

### 3. Estrazione Autori da Sommario
✅ **Nuovo:** Parsing HTML del sommario  
✅ Formato "Autore: Titolo" riconosciuto  
✅ 52/52 racconti estratti nell'antologia Asimov

### 4. Pattern Flessibili
✅ 5 regex patterns per titoli originali  
✅ Gestisce `&nbsp;`, `<br/>`, varianti di formattazione

### 5. TOC (Table of Contents) Reader
✅ Legge file `toc.ncx`  
✅ Identifica pattern "Autore: Titolo"  
✅ Fallback se sommario HTML non disponibile

## Struttura File Output

```
ebook-parser/
├── output/              # File JSON generati
│   ├── libro1.json
│   └── libro2.json
├── logs/                # Log di debug
│   ├── libro1_debug_TIMESTAMP.log
│   └── libro2_debug_TIMESTAMP.log
└── reports/             # CSV reports (con flag --csv)
    └── report_TIMESTAMP.csv
```

## Comandi Utili

### Vedere solo il numero di storie
```bash
./target/debug/ebook-parser -f "libro.epub" -d 2>&1 | grep "stories:"
```

### Verificare il tipo libro rilevato
```bash
grep "Book classified" logs/ultimo_log.log
```

### Controllare il parsing del TOC
```bash
grep "TOC entry:" logs/ultimo_log.log
```

### Vedere quali autori sono stati estratti
```bash
grep "Extracted story:" logs/ultimo_log.log
```

## Troubleshooting

### Problema: "No stories found"
**Soluzione:** 
- Verifica che il libro abbia un sommario HTML (file content002.xhtml o simile)
- Controlla i log per vedere se il sommario è stato trovato
- Alcuni libri hanno formati non standard

### Problema: "Authors empty"
**Soluzione:**
- Verifica il formato del sommario nel log
- Il parser cerca pattern "Autore: Titolo"
- Formati diversi potrebbero non essere riconosciuti

### Problema: "Few stories extracted"
**Soluzione:**
- Controlla `book_type` nel log
- Se è "Unknown" invece di "Anthology", il limite potrebbe essere 150 righe
- Verifica che il sommario sia stato parsato correttamente

## Performance

| Operazione | Tempo Tipico |
|------------|--------------|
| Libro singolo | 10-70ms |
| Antologia 52 racconti | 13-56ms |
| Batch 9 libri | < 1 secondo |

## Prossimi Passi

1. **Integrazione Database:** Salva i dati estratti in SQLite
2. **Web Interface:** Visualizza la libreria analizzata
3. **Classificazione ML:** Migliora riconoscimento tipo libro
4. **Export formati:** PDF, XLSX oltre a JSON

## File di Documentazione

- `IMPLEMENTATION_SUMMARY.md` - Dettagli tecnici implementazione
- `TEST_RESULTS.md` - Risultati completi dei test
- `USAGE_GUIDE.md` - Guida uso avanzato
- `QUICK_START.md` - Questo file

## Supporto

Per problemi o domande:
1. Controlla i log in `logs/`
2. Verifica `TEST_RESULTS.md` per casi simili
3. Consulta `USAGE_GUIDE.md` per uso avanzato

---

**Versione:** 1.0.0  
**Data:** 2025-12-17  
**Status:** Production Ready ✅
