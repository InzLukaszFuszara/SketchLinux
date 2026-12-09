# Pierwsze kroki

*Krótki przewodnik po polsku, dla wersji 0.3. Pełny podręcznik jest po angielsku: [[Home]].*

SketchLinux to wolny program do szkicowania w 3D dla Linuksa, oparty na krzywych Béziera.
Program jest we wczesnej fazie rozwoju. W wersji 0.3 można:

- oglądać modele, otwierać i zapisywać dokumenty i cofać każdą zmianę;
- zaznaczać elementy na wiele sposobów, także warstwa po warstwie w przekroju;
- ustawiać płaszczyzny szkicu;
- przesuwać, obracać, skalować, odbijać i kopiować obiekty;
- eksportować model do MuJoCo.

**Narzędzi do rysowania jeszcze nie ma**: krzywe pojawią się w wersji 0.4.

![Okno SketchLinux po polsku, z kartą Zaznaczanie, historią zaznaczenia i zapytaniem, w ciemnym stylu](https://raw.githubusercontent.com/InzLukaszFuszara/SketchLinux/main/design/screenshots/m3-dark-select-query-pl.png)

## Instalacja

Pobierz plik ze [strony wydań](https://github.com/InzLukaszFuszara/SketchLinux/releases):

```bash
chmod +x SketchLinux-0.3.5-x86_64.AppImage && ./SketchLinux-0.3.5-x86_64.AppImage
```

Na Windows (od wersji 0.3) uruchom instalator `SketchLinux-<wersja>-x86_64-setup.exe`: doda
SketchLinux do menu Start i będzie otwierał dokumenty `.skl`.

Program mówi po polsku, jeśli pulpit jest po polsku. Aby wymusić język, uruchom go z
`LANGUAGE=pl` (albo `LANGUAGE=en`) przed poleceniem. Potrzebny jest sterownik grafiki z
obsługą Vulkan 1.2.

## Okno

- **Pasek nagłówka** u góry: przyciski cofania i ponawiania, nazwa dokumentu (• oznacza
  niezapisane zmiany) i **Menu główne** ☰.
- **Wstążka** z kartami **Widok**, **Płaszczyzna**, **Przekrój**, **Zaznaczanie** i
  **Modyfikuj**. Kartę otwiera Alt i podkreślona litera: Alt+W, Alt+P, Alt+R, Alt+Z, Alt+M. Ctrl+F1 zwija wstążkę. Gdy
  karta jest szersza od okna, na jej brzegu pojawia się strzałka: wskaż ją, a wstążka się
  przewinie. W wąskim oknie karty są w menu ☰ pod paskiem nagłówka.
- Pole **Wymiary** na dolnym pasku służy do wpisywania wartości.
- **Widok 3D** z **kostką nawigacyjną** w prawym górnym rogu.
- **Panel boczny** (F9) ze stronami **Właściwości**, **Struktura**, **Historia** i
  **Biblioteka**.

Przy pierwszym uruchomieniu pojawia się **Przewodnik powitalny**. Pusty dokument proponuje
**Bibliotekę komponentów**: otwiera stronę **Biblioteka** panelu bocznego, z której gotowe
części przeciąga się do widoku 3D (tę samą stronę otwiera **Biblioteka** na zakładce
**Widok**).

## Oglądanie modelu

| Czynność | Mysz | Klawiatura |
|---|---|---|
| Obrót | Przeciągnij lewym przyciskiem | Strzałki (o 15°) |
| Przesunięcie | Przeciągnij prawym przyciskiem albo Shift + przeciągnij | |
| Przybliżenie | Kółko myszy (w stronę wskaźnika) | + i − |
| Pokaż całość | | Home |
| Widok z przodu, z prawej, z góry, izometryczny | Kostka nawigacyjna | 1, 3, 7, 0 |
| Prawy przycisk (touchpad, ekran dotykowy) | Przytrzymaj lewy przycisk w miejscu przez sekundę | |

Kliknij ścianę, krawędź albo narożnik kostki, aby spojrzeć z tej strony (26 widoków).
Jednostkę (mm, cm, m, cale, stopy) wybierzesz na karcie **Widok**. Nowy dokument zaczyna się
w jednostce wybranej ostatnio. Długości można wpisywać z przecinkiem dziesiętnym, np. `2,5 cm`.

## Zaznaczanie

- **Kliknięcie** zaznacza element. **Shift** dodaje, **Ctrl** przełącza, **Ctrl+Shift**
  odejmuje, **Alt** zostawia część wspólną. **Esc** czyści zaznaczenie.
- Na karcie **Zaznaczanie** przyciski **Wierzchołki**, **Krawędzie**, **Ściany** i
  **Obiekty** decydują, co da się kliknąć. Gdy włączone są np. tylko **Wierzchołki**,
  kliknięcie ściany zaznacza jej najbliższy narożnik.
- **Wszystko** (Ctrl+A) i **Odwróć** (Ctrl+I). **Odwróć** zaznacza wszystko oprócz tego,
  co jest zaznaczone (tych samych rodzajów, wszędzie w modelu).
- Grupa **Zakres**: **Swobodne** zaznacza tylko to, co widać w widoku 3D (cięcie, izolowana
  warstwa, włączona płaszczyzna przekroju i ukryte tagi chowają resztę), a **W przekroju**
  tylko to, co sięga do warstwy przekroju na aktywnej płaszczyźnie; ten zakres izoluje
  warstwę. Powrót z niego do zakresu Swobodne wyłącza widok przekroju (tryb i izolację).
  Zaznaczenie zostaje przy
  przełączaniu płaszczyzn przekroju i po pokazaniu całego modelu.
- **Zapytanie** (Ctrl+F), np. `face.area < 1 mm²` albo `face.normal.z > 0.9`. Nazwy w
  zapytaniach są po angielsku; opis języka: [[Selection]].
- Strona **Historia** w panelu bocznym pokazuje każdy krok zaznaczania. Krok można wyłączyć,
  a zaznaczenie przelicza się od nowa. Kroki zaznaczania cofa Ctrl+Alt+Z, niezależnie od
  cofania zmian w modelu.

## Płaszczyzny, przekroje i przekształcenia

- Karta **Płaszczyzna** ustawia płaszczyznę szkicu. Pola **X**, **Y**, **Z** to
  położenie jej początku w aktywnej jednostce: wpisz np. `1 cm`, a w dokumencie w milimetrach
  pole pokaże `10 mm`. Nowy dokument zaczyna się w
  jednostce wybranej ostatnio, a zmiana jednostki nie zmienia modelu (pudło 10 mm staje się
  pudłem 1 cm). Wpisz wartości i naciśnij Enter w dowolnym z pól. Płaszczyznę obracają okręgi
  gizma, tak jak na karcie **Modyfikuj**: okręgi wokół U i W ją pochylają, okrąg wokół N
  obraca ją w jej własnej płaszczyźnie. Kąty wokół osi świata (najpierw X, potem Y, potem Z)
  można też wpisać w polu **Wymiary**, np. `kąty 90; 0; 0`. Jednostkę kąta (stopnie albo
  radiany) wybiera się na karcie **Widok** obok jednostek. Kąty `0; 0; 0` to plan podłogi,
  `90; 0; 0` to płaszczyzna przednia. Pole **Rozmiar** w grupie **Rozmiar** ustala szerokość (wzdłuż U)
  i wysokość (wzdłuż W) aktywnej płaszczyzny, np. `2 m; 1 m`, `1/2 m; 3/4 m` albo `50 %; 50 %`; puste pole
  albo `auto` dopasowuje ją do modelu. Więcej: [[Sketch planes]].
- Karta **Przekrój** przecina model warstwą, która leży zawsze na aktywnej płaszczyźnie,
  wyśrodkowana na niej, i jest rysowana jako pomarańczowy pas wokół płaszczyzny. Ctrl+M
  zmienia tryb (Wyłączony, Podświetlenie, Prześwietlenie, Cięcie), **Izoluj** obok **Cięcia**
  pokazuje tylko warstwę w każdym trybie, także Wyłączony (działa niezależnie od
  przycisków trybów i ich nie zmienia), a pole **Głębokość** ustala jej grubość (w nowym dokumencie 1 jednostka). `[` i `]`
  przesuwają płaszczyznę razem z warstwą przez model. **Dodaj płaszczyznę przekroju** zapamiętuje
  całą warstwę, po obu stronach płaszczyzny. **Potnij na płaszczyzny** dodaje jednym krokiem
  płaszczyzny przekroju przez cały model, równoległe do aktywnej płaszczyzny, co jedną
  głębokość przekroju; ich warstwy pokrywają cały model. Każda płaszczyzna przekroju pamięta swoje
  położenie, obrót, rozmiar i głębokość (widać je po najechaniu na jej wiersz w Strukturze).
  Włączona w Strukturze płaszczyzna przekroju rysuje swoją własną warstwę, także przy
  włączonym trybie przekroju albo **Izoluj**.
- Karta **Modyfikuj** działa na tym, co zaznaczono na karcie **Zaznacz** (kliknięcia w widoku
  nie zmieniają tu zaznaczenia). Wybierz narzędzie (**Przesuń**, **Skaluj**), wpisz
  wartość w polu **Wymiary**, np. `0; 0; 50 mm`, i naciśnij Enter. **Odbij** działa od razu po
  naciśnięciu, a **Szyk** pyta o liczbę i krok, np. `5; 20 mm`. Układ narzędzia ma
  **Położenie** X, Y, Z w jednostce dokumentu, a obrót daje mu źródło (np. aktywna płaszczyzna,
  wybrana ściana, widok); źródło **Zaznaczenie** stawia go w środku zaznaczenia.
  **Kopia** przekształca kopię zamiast oryginału. Można też przeciągać strzałki i okręgi
  gizma, które stoi w środku zaznaczenia i przechodzi do środka nowego zaznaczenia (bez
  zaznaczenia gizma nie ma): oś pod kursorem podświetla się na bursztynowo, a
  kliknięcie prawym przyciskiem (albo przytrzymanie lewego przez sekundę) pozwala wpisać
  wartość z klawiatury. Obraca się okręgami gizma, przy każdym narzędziu. Przy zakresie
  **W przekroju** przesuwanie, obracanie (okręgami gizma), skalowanie i **Odbij** najpierw wycinają warstwę
  przekroju z zaznaczonych obiektów (oba cięcia domknięte płaskimi ścianami), a zmieniają tylko
  ten wycinek, który staje się nowym obiektem, np. „Block – wycinek”. Z włączoną **Kopią**
  obiekty zostają całe, a zmienia się kopia wycinka. Więcej:
  [[Moving and copying]].
- **Wytnij** (✂) na karcie **Modyfikuj** wydziela to, co leży w przekroju, z zaznaczenia jako
  osobny obiekt. Zaznaczony obiekt jest cięty i oba cięcia są domknięte; zaznaczone ściany
  (albo ich wszystkie krawędzie lub wierzchołki) tracą tylko części w przekroju, bez
  domykania. Cięty obiekt staje się grupą o tej samej nazwie z resztą obiektu i wycinkiem,
  który zostaje zaznaczony. Z włączoną **Kopią** obiekt zostaje cały. Działa przy włączonym
  przekroju (zakres **W przekroju**, tryb przekroju, **Izoluj** albo włączona płaszczyzna
  przekroju).
- **Usuń** na karcie **Modyfikuj** (albo klawisz Delete) usuwa zaznaczone
  wierzchołki, krawędzie, ściany i obiekty.
- Dwukrotne kliknięcie grupy albo komponentu otwiera go do edycji; Esc zamyka.

## Dokumenty, cofanie i oś czasu

- Dokumenty to pliki `.skl`: **Otwórz** (Ctrl+O), **Zapisz** (Ctrl+S), **Zapisz jako…**
  (Ctrl+Shift+S), ☰ → **Otwórz ostatnie**. Plik można też upuścić na okno.
- **Cofnij** (Ctrl+Z) i **Ponów** (Ctrl+Shift+Z) działają dla każdej zmiany w modelu.
- Program co dwie minuty zapisuje w tle kopię pracy. Po awarii przy następnym uruchomieniu
  pyta **Odzyskać niezapisaną pracę?** — wybierz **Odzyskaj** i zapisz dokument.
- ☰ → **Parametryczna oś czasu** pokazuje u dołu okna wszystkie operacje. Kliknij operację, aby
  wycofać model do miejsca po niej, wyłączyć ją albo usunąć.
- Strona **Struktura** pokazuje grupy, komponenty, bryły, tagi i zestawy zaznaczenia.
  Kliknięcie zaznacza wiersz, a Enter albo dwukrotne kliknięcie otwiera grupę lub komponent.
  Strzałka po lewej stronie grupy rozwija ją i zwija.
  F2 zmienia nazwę, Spacja pokazuje lub ukrywa tag, Delete usuwa.
- Strona **Biblioteka** zawiera 100 gotowych części (licencja CC BY-SA 4.0) i części z Twoich
  folderów. Przeciągnij część do widoku 3D, a stanie na aktywnej płaszczyźnie; Enter wstawia ją
  w początku płaszczyzny.

## Gdzie szukać dalej

- **Paleta poleceń** (Ctrl+K): wpisz, co chcesz zrobić.
- **Skróty klawiszowe** (Ctrl+?): wszystkie skróty.
- Pełny podręcznik (po angielsku): [[Window and navigation]], [[Documents and files]],
  [[Undo and timeline]], [[Sketch planes]], [[Selection]], [[Moving and copying]],
  [[Groups, components and tags]], [[Simulation in MuJoCo]], [[Keyboard shortcuts]],
  [[Troubleshooting]].
- Problemy zgłaszaj w [Issues](https://github.com/InzLukaszFuszara/SketchLinux/issues).
