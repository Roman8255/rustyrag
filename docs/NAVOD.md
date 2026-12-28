# RustyRag: návod

RustyRag vám pomôže nájsť, čo potrebujete, vo vašich faktúrach, zmluvách a tabuľkách.
Všetko sa deje vo vašom počítači. Dokumenty sa nikam neposielajú.

Nemusíte sa báť, že niečo pokazíte: program pracuje s kópiami a vaše pôvodné súbory nemení ani nemaže.

Ak program ešte nemáte v počítači, poproste o inštaláciu niekoho, kto sa tomu rozumie (návod pre neho je v
[README](../README.md)).

## Ako program vyzerá

Vľavo sú štyri stránky:

- **Hľadať**: tu sa pýtate.
- **Dokumenty**: zoznam vašich súborov.
- **Modely**: pomocníci, ktorých si môžete stiahnuť.
- **Nastavenia**: jazyk, vzhľad a ďalšie voľby.

![Úvodná obrazovka](screenshots/welcome-light.png)

*Obrázky v návode sú s vymyslenými dokumentmi a skúšobnými pomocníkmi.*

## 1. Pridajte dokumenty

Máte tri možnosti:

- súbory alebo celý priečinok **potiahnite myšou** do okna programu,
- stlačte **Vybrať súbory**,
- stlačte **Vybrať priečinok**.

Program prečíta PDF, Word (súbory s koncovkou `.docx`), Excel, CSV a obyčajné textové súbory. Fotografie a skeny
(PNG, JPG) prečíta až po stiahnutí modelu na čítanie na stránke **Modely**.

Na stránke **Dokumenty** uvidíte pri každom súbore, ako je na tom. Keď sa tam napíše **Pripravené na hľadanie**,
je hotový.

![Zoznam dokumentov](screenshots/documents-light.png)

## 2. Hľadajte

1. Kliknite na **Hľadať**.
2. Napíšte slovo, číslo, meno alebo celú otázku, napríklad „faktúra za papier“ alebo „Kedy sa platí nájom?“.
3. Stlačte **Enter**.

Diakritiku písať nemusíte: „faktura“ nájde aj „faktúra“.

Pod políčkom sa objavia **nájdené úryvky**. Pri každom vidíte, z ktorého súboru je (a pri PDF aj stranu).
Tlačidlom **Otvoriť súbor** si ho otvoríte.

![Výsledky hľadania](screenshots/result-light.png)

## 3. Hľadanie podľa významu (odporúčame)

Bežné hľadanie nájde slová, ktoré ste napísali. Hľadanie podľa významu vie nájsť aj vetu, ktorá hovorí to isté
inými slovami. Treba na to jeden raz stiahnuť pomocníka:

1. Kliknite na **Modely**.
2. Pri **Multilingual E5 Small** stlačte **Stiahnuť (488 MB)**. Potrebujete internet a chvíľu času.
3. Počkajte, kým program prejde vaše dokumenty. Medzitým môžete pracovať.

Nad výsledkami potom môžete zapínať a vypínať, podľa čoho sa hľadá: **presných slov** a **významu**.

## 4. Napísaná odpoveď (nemusíte)

Program vie z nájdených úryvkov napísať krátku odpoveď. Na stránke **Modely** si stiahnite model na odpovede
(Gemma 3 4B má 2,5 GB). Potom pri výsledkoch stlačte **Napísať odpoveď**. Trvá to chvíľu, na staršom počítači dlhšie.

> **Dôležité:** odpoveď môže byť nesprávna. Sumy, dátumy a čísla účtov si vždy overte priamo v súbore.
> Čísla v hranatých zátvorkách, napríklad [1], ukazujú, z ktorého úryvku odpoveď vychádza.

## Časté otázky

**Súbor sa nedá prečítať, píše „V tomto súbore nie je žiadny text“.**
Je to asi sken alebo fotografia. Na stránke **Modely** si stiahnite model na čítanie skenov (1,5 GB); program ich
potom prečíta, asi 20 sekúnd na plnú stranu. Lepšie výsledky dá pôvodný súbor, napríklad PDF
priamo z účtovného programu alebo Word.

**Mám starý Word (`.doc`).**
Otvorte ho vo Worde a uložte ako `.docx`, potom pridajte ten.

**Súbor je chránený heslom.**
Uložte si kópiu bez hesla a pridajte tú.

**Súbor som opravila, ale program ukazuje starý text.**
Program má vlastnú kópiu z času, keď ste súbor pridali. Na stránke **Dokumenty** starú verziu odstráňte tlačidlom
**Odstrániť** a opravený súbor pridajte znova. Aj tlačidlo **Otvoriť** otvára túto kópiu, preto zmeny robte vždy
v pôvodnom súbore, nie v nej.

**Ak dokument odstránim z programu, zmaže sa aj môj súbor?**
Nie. Odstráni sa len z RustyRag.

**Nič sa nenašlo.**
Skúste menej slov alebo iné slová. Na stránke **Dokumenty** skontrolujte, či tam súbor je a je pripravený.

**Potrebujem internet?**
Iba na stiahnutie pomocníka na stránke **Modely**. Inak nie.

**Kde sú moje údaje a sú zabezpečené?**
V priečinku, ktorý ukazuje stránka **Nastavenia**. Nie sú šifrované, preto majte počítač chránený heslom a nenechávajte
ho bez dozoru.

**Chcem tmavý vzhľad alebo angličtinu.**
V **Nastaveniach** si zvolíte svetlý alebo tmavý vzhľad a jazyk.
