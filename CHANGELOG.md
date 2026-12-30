# Journal des changements

Format : une section par version publiée (la plus récente en haut). La section « Non publié »
regroupe ce qui partira dans la prochaine version. Voir « Publier une version » dans le README.

## Non publié

## 0.7.7 (2026-12-30)

### Changé
- Nouveau logo : un œil entre quatre équerres (fenêtre, barre latérale, icône Windows et Linux).

## 0.7.6 (2026-12-21)

### Ajouté
- Réglages › Apparence : nouvelle option « Matière », qui donne le fond de toute la fenêtre. Quatre choix à voir en direct : Opaque (fond plein), Transparent, Verre (la fenêtre laisse voir le flou du bureau, KDE sous Linux ou acrylique sous Windows 11) et Aquarelle (le fond d'écran flouté).
- Réglages › Apparence : pour la matière Transparent ou Verre, réglage de la teinte et de son opacité. Pour l'Aquarelle, réglages du flou et des couleurs du fond d'écran.
- Réglages › Apparence : option « Suivre la matière Entraille » pour reprendre la matière du thème Entraille (la teinte reste celle de WorkTable). Grisée si Entraille n'est pas installé.
- La matière s'affiche aussi sur l'écran de connexion, avant de se connecter.

### Changé
- Réglages › Apparence : le « Style de fenêtre » (Windows ou macOS Custom) se choisit désormais en deux tuiles avec aperçu, comme le choix du thème.
- Réglages : les cases à cocher sont remplacées par des interrupteurs encadrés, avec une courte explication sous chaque titre. Les interrupteurs activés prennent la couleur d'accent du thème. Ils concernent l'orthographe (et ses dictionnaires français et anglais), les notifications, l'heure, le petit son et « Fusionner avec le système ».
- Les cartes et les panneaux gardent leur couleur : seul le fond de la fenêtre change avec la matière.

## 0.7.5

### Ajouté
- Linux : raccourcis globaux pour ouvrir / cacher WorkTable (Ctrl+Maj+Espace par défaut) et pour le quitter. Ils se règlent dans Réglages et marchent même quand l'app n'a pas le clavier.
- Linux : ✕ et Alt+F4 cachent la fenêtre (avec une animation) au lieu de quitter l'app. Elle continue de tourner en arrière-plan (mails, notifications), et un clic sur une notification la rouvre.
- Linux : relancer WorkTable rouvre l'app déjà ouverte en arrière-plan au lieu d'en lancer une deuxième. Après une mise à jour, la nouvelle version attend la fermeture de l'ancienne.

## 0.7.4

### Ajouté
- Réglages › Apparence : option « Fusionner avec le système ». La fenêtre prend le cadre du système (coins arrondis, boutons réduire, agrandir et fermer, déplacement et redimensionnement). Elle s'applique sans redémarrage, fenêtres détachées comprises. Les boutons de l'app (détacher, épingle) restent à droite.
- Réglages › Apparence : choix du « Style de fenêtre », Windows (barre actuelle, par défaut) ou macOS Custom, repris du thème Linux Entraille. Trois pastilles rondes orange, verte et rouge à droite, avec leurs symboles au survol. La pastille survolée s'assombrit, et les pastilles deviennent grises quand la fenêtre est inactive. Les fenêtres ont des coins arrondis et un fin contour, sauf quand elles sont agrandies. Option grisée quand « Fusionner avec le système » est cochée.

### Changé
- Linux : WorkTable démarre désormais en X11 (via XWayland sous Wayland) pour une saisie au clavier et des clics plus fiables. Pour garder Wayland, lancer l'app avec la variable WORKTABLE_WAYLAND=1.

## 0.7.3

### Ajouté
- Linux : WorkTable s'installe désormais avec un simple script, sans droits administrateur (prévu pour Rocky Linux 10). Une archive d'installation est publiée avec chaque version. WorkTable apparaît dans le menu des applications, avec son icône.
- Linux : la mise à jour automatique est disponible depuis Réglages › Général, comme sous Windows.
- Linux : les identifiants du compte NAS et du compte Google sont gardés dans le trousseau du système (GNOME Keyring ou KWallet). Ils restent en place après un redémarrage.

### Corrigé
- Mise à jour : le fichier téléchargé est enregistré dans un dossier privé à WorkTable, pour plus de sécurité.

## 0.7.2

### Ajouté
- Notes : sélection de plusieurs paragraphes, ou de toute la note, pour la copier. Glisser d'un bloc à l'autre, Maj + clic, ou Ctrl+A deux fois (une fois le bloc, une deuxième fois toute la note). Les blocs sélectionnés sont surlignés.
- Notes : avec des blocs sélectionnés, Ctrl+C copie en Markdown (titres, listes, cases, citations, code), Ctrl+X coupe, Suppr ou Retour arrière supprime, Échap annule. Fonctionne aussi sur une note en lecture seule (copie uniquement).

## 0.7.1

### Ajouté
- Tâches : nouvel état « En attente » pour une tâche qui attend quelqu'un ou quelque chose. On indique de qui ou de quoi il s'agit, avec une date de relance facultative. Un rappel apparaît quand la relance est passée ou après 3 jours.
- Tâches : nouvel état « En pause ».
- Tâches : étapes, dont des étapes de validation datées.
- Tâches : champs à remplir pour chaque tâche.
- Tâches : rattachement à une tâche de mails, messages, fichiers Drive, événements et notes.
- Tâches : une note peut être liée à une tâche. Un lien de retour dans la note rouvre la tâche.
- Tableau de bord : panneau Tâches en galerie, avec une section par état et des cartes côte à côte. Les sections se replient. Glisser une carte change son état, et un clic sur une carte ouvre la tâche dans le tableau.
- Nouveau tableau des tâches dans sa propre fenêtre (bouton « ⤢ Ouvrir le tableau ») : liste par état à gauche, fiche détaillée à droite.

### Corrigé
- La recherche Ctrl+Espace et les actions de navigation lancées depuis une fenêtre détachée s'appliquent désormais dans cette fenêtre.
- Une image ouverte depuis un mail ou un message s'affiche dans la fenêtre détachée et non plus dans la fenêtre principale.

### Changé
- Tâches : un double-clic sur une carte ne renomme plus la tâche. On passe par le clic droit ou par la fiche.
- Attention : un poste resté en 0.7.0 ne peut pas relire une liste de tâches synchronisée qui contient les états « En attente » ou « En pause ». Mettre à jour tous les postes.

## 0.7.0

### Ajouté
- Onglets détachables : Calendrier, Mail, Messages, Notes, Drive, Plannings et Blueprint peuvent s'ouvrir dans leur propre fenêtre, avec le bouton de la barre de titre.
- Maintenir le clic sur l'icône d'un onglet dans la pilule puis la tirer hors de la barre ouvre cet onglet dans une fenêtre : une copie de l'icône se construit sur un disque blanc à mesure qu'on s'éloigne (visible même hors de WorkTable). Relâchée assez loin, la fenêtre s'ouvre sous la souris.
- Plusieurs fenêtres du même onglet sont possibles, chacune avec sa propre navigation, sa vue, ses volets et ses brouillons.
- Épingle « Toujours au premier plan » ; position et taille de chaque fenêtre mémorisées sur ce PC, et fenêtres rouvertes au lancement.
- Fermer la dernière fenêtre d'un onglet le ramène dans WorkTable. À sa place, un message propose « Ramener ici », « Afficher la fenêtre » ou « Ouvrir une autre fenêtre ».
- Ctrl + Espace fonctionne dans toutes les fenêtres.
- Masquer WorkTable (✕ ou Ctrl + Maj + Espace) masque aussi les fenêtres détachées, qui reviennent à leur place à l'affichage.

## 0.6.1

### Ajouté
- Mail : l'historique cité d'une réponse (Gmail, Outlook, Apple Mail, Thunderbird, texte « > ») est replié derrière un bouton « ··· ». Un message transféré reste affiché.
- Mail : les « boutons » des newsletters s'affichent en pastille cliquable.
- Mail : alerte ⚠ au survol d'un lien dont le texte affiche un autre site que sa vraie destination.
- Mail : Ctrl + molette sur le volet de lecture change la taille du texte (mémorisée). « Texte NN % » en haut permet de revenir à 100 %.
- Mail : largeur de lecture limitée (760 px) et centrée quand le volet est large.
- Mail : filets, exposants et surlignages conservés ; images d'une même ligne côte à côte (logos, icônes) ; puces de liste en retrait suspendu ; plus d'air avant les titres, listes plus serrées, barres de citation continues.
- Drive : les Drives partagés de la colonne de gauche sont encadrés, colorables au clic droit (10 couleurs ou aucune) et réordonnables par glisser-déposer. L'ordre et les couleurs sont synchronisés avec le NAS.
- Drive : les titres trop longs de la colonne de gauche passent sur plusieurs lignes au lieu d'être coupés.
- Recherche (Ctrl+Espace) : catégories PDF, PNG et Dossiers.
- Écran de connexion : centré dans la fenêtre, dans un bloc qui apparaît en fondu ; « Se connecter » sur fond plein, « Autre compte » et « Continuer sans compte » en boutons de même largeur, sous un filet.

### Corrigé
- Mail : le texte caché par l'expéditeur (aperçu des newsletters, blocs mobile) ne s'affiche plus.
- Mail : le texte des newsletters ne se retrouve plus centré.
- Mail : les liens prennent la couleur de lien du thème (avant : blanc, invisibles en thème clair). Les couleurs imposées par l'expéditeur restent lisibles en thème clair.
- Mail : le texte justifié s'affiche aligné à gauche, sans espaces étirés.
- Mail : les images hébergées refusées par certains serveurs s'affichent, ainsi que celles dont l'adresse n'a pas de protocole (//…). L'emplacement réservé pendant le chargement est plus petit.
- Ouverture après la connexion sans à-coups : l'écran de connexion se fige puis passe en douceur à sa version floutée (« Ouverture… »), l'app se met en place dessous, puis le voile s'efface. Avant, l'app apparaissait nette, puis floue d'un coup, avant le fondu.

## 0.6.0

### Ajouté
- Écran de connexion à chaque lancement, avant le chargement des données. Si un compte est retenu, son image et son nom s'affichent : un clic sur « Se connecter » (ou Entrée) suffit. Sinon, le mot de passe est redemandé, et vérifié sur ce PC même hors ligne.
- Sans compte sur ce PC, le formulaire de connexion au NAS s'affiche (code d'invitation au premier login). Liens « Autre compte » et « Continuer sans compte ». Case « Retenir mon compte ».
- Après la connexion, le tableau de bord apparaît en fondu flou.
- Non-lus partagés entre postes : une conversation Chat lue sur un autre PC, sur le téléphone ou sur le web n'affiche plus sa pastille.
- Le compteur de la boîte de réception reste à jour même quand un autre dossier est affiché.

### Modifié
- Pas d'écran de connexion après un redémarrage dû à une connexion, à « Continuer sans compte » ou à une mise à jour.
- Le mot de passe protège seulement l'accès à l'interface : les fichiers du PC ne sont pas chiffrés par lui.
- La synchro de démarrage et la reprise du compte Google se font après l'écran de connexion.
- L'état de lecture des conversations Chat est copié dans la synchro du NAS, pour être juste dès le démarrage.

## 0.5.4

### Ajouté
- Panneau Compte : les autres comptes déjà connectés sur ce PC apparaissent en bulles semi-transparentes derrière l'image du compte ; un clic sur une bulle ouvre ce compte.

### Modifié
- Panneau Compte : en-tête centré, image du compte plus grande, nom affiché dessous en plus grand. « Connecter un nouveau compte » et « Se déconnecter » sont centrés, séparés du reste par un filet. Le menu « Changer de compte » est remplacé par les bulles.
- Ctrl+Espace, Compte et Réglages : les panneaux sur fond flouté disparaissent en fondu, et le flou se calcule sans bloquer WorkTable à l'ouverture.
- Émojis en couleur : analysés une seule fois par texte, et non plus à chaque image.
- Mails et conversations Chat : la liste ne dessine que ce qui est visible, plus fluide sur les longues listes.
- Conversation Chat : n'est plus recopiée à chaque image.
- Barre latérale : les aperçus ne sont calculés qu'au survol.
- Réglages : plus recopiés à chaque image. L'état de connexion au NAS est gardé en mémoire 2 s (rien de secret).
- Version distribuée mieux optimisée, et `cargo run` plus fluide.

## 0.5.3

### Ajouté
- Réglages : ce n'est plus un onglet mais un panneau sur fond flouté, comme Ctrl+Espace, ouvert et fermé par la pilule ⚙️ (Échap ou un clic à côté le ferment). Tous les réglages y sont, en sections séparées par des filets ; le panneau laisse le même écart à gauche et à droite (16 % de la fenêtre).
- Comptes séparés : chaque compte NAS a ses propres données sur le PC (`profiles\<identifiant>\` : réglages, notes, secrets, état de synchro, cache). Au premier lancement, les données actuelles sont rangées dans le dossier du compte connecté (sinon `_local`).
- Panneau Compte : bouton « Changer de compte » à droite du nom (comptes de ce PC, ajout d'un compte, déconnexion). Ouvrir un autre compte redémarre WorkTable sur ses données.
- Compte Google rattaché au compte NAS : identifiants et connexion synchronisés, chiffrés avec une clé tirée de la clé du compte NAS ; repris tout seuls sur un autre PC.
- Adresses du serveur de synchro, d'HyperPlanning et de l'espace web : modifiables seulement après « Éditer » (puis Valider ou Annuler).
- Compte : une petite copie de l'image de profil affichée est envoyée au NAS, pour la console (onglet Synchro). Avec « Initiales », elle est retirée.

## 0.5.2

### Ajouté
- Pastille « Compte » en haut de la barre latérale, avec l'image du compte : photo Google par défaut, initiales (prénom et nom Google) ou image importée. Le choix et l'image suivent le compte NAS.
- Panneau Compte (clic sur la pastille), sur fond flouté comme Ctrl+Espace : image de profil, compte NAS (connexion, poids total et quota, PC synchronisés avec « Révoquer »), compte Google et HyperPlanning. Ces connexions quittent les Réglages.
- Synchro : l'adresse et l'identifiant HyperPlanning suivent le compte (`config\hyperplanning.json`) ; les mots de passe restent propres à chaque poste. L'ancien fichier est repris tout seul.

### Corrigé
- Synchro : les clés et les caches (messages, Hyperplanning, personnes) ne sont plus synchronisés. Les clés sont protégées par Windows et illisibles sur un autre PC : chaque poste en recréait sans cesse, ce qui renvoyait aussi les caches et faisait grossir l'espace utilisé sur le NAS. Au premier échange, ils sont supprimés du serveur ; chaque poste garde les siens.
- Synchro : la fenêtre s'ouvre sans attendre l'envoi des changements, fait en arrière-plan juste après.
- Synchro : un changement reçu dont le contenu a été perdu est redemandé au serveur au lieu d'être ignoré.

## 0.5.1

### Corrigé
- Synchro : WorkTable ne se lançait plus (boucle au démarrage) quand une clé ou un cache synchronisé était différent d'un poste à l'autre. La version reçue l'emporte désormais, et les caches se reconstruisent.

## 0.5.0

### Ajouté
- Réglages › Compte NAS : synchronisation des données avec le serveur NAS (Mac mini) pour les
  retrouver sur chaque poste. Premier login avec le code d'invitation de la console du NAS (code de
  récupération affiché une fois), puis identifiant + mot de passe. Notes, tâches, Blueprints,
  réglages, contacts, onglets perso et caches (messages, contacts, plannings) sont chiffrés sur le
  poste avant l'envoi. Les changements des autres postes s'appliquent au démarrage (bouton
  « Redémarrer et appliquer ») ; un même fichier JSON modifié sur deux postes est fusionné, sinon
  la version d'ici est gardée en copie « conflit ». Postes connectés et « Révoquer ».

### Corrigé
- Tâches, rappels et bases de surlignage : identifiants uniques (date + hasard) au lieu de 1, 2,
  3…, pour que deux postes synchronisés ne créent pas le même.

## 0.4.51

### Ajouté
- Messages et Mail : clic droit sur une image jointe › « Télécharger l'image… » (fenêtre
  « Enregistrer sous », dossier Téléchargements par défaut). Dans Mail : pièces jointes images et
  image de la fenêtre d'aperçu.
- Mail › Annuaire : clic droit sur un contact › « Retirer de l'annuaire ».

### Corrigé
- Messages : Maj+Entrée revient à la ligne (il envoyait le message).
- Mail : Maj+Entrée revient à la ligne dans le paragraphe (Entrée crée toujours un nouveau
  paragraphe).

## 0.4.4

### Ajouté
- Messages : recherche des personnes dans l'annuaire de l'école. Dans « Rechercher une personne »
  et « Nouvelle conversation », un nom suffit : les personnes trouvées (avec qui aucune conversation
  n'existe encore) s'affichent, un clic ou « Ouvrir » démarre la conversation. Plus besoin de taper
  l'adresse complète.

## 0.4.3

### Ajouté
- Blueprint, action « Ranger un mail dans un groupe » : nouvelle option « Retirer de la boîte de
  réception ».
- Mail : liste des adresses en spam (Réglages › Adresses en spam, bouton Retirer). « Spam » ajoute
  l'adresse de l'expéditeur, « Pas un spam » la retire. Les futurs mails de ces adresses partent
  directement dans les spams de Gmail, sans notification.
- Recherche (Ctrl+Espace) : photo de profil Google Chat des personnes. Les photos sont gardées en copie
  locale chiffrée et ne sont téléchargées qu'une seule fois.
- Recherche : pastille du type de fichier Drive (Docs, Sheets, Slides, PDF, dossier…), comme dans
  l'onglet Fichiers.

### Modifié
- Blueprint, event « Mail reçu » : les mots-clés sont aussi cherchés dans le nom de l'expéditeur, son
  adresse et sa fiche contact. « @artfx » ne correspond qu'au domaine de l'adresse de l'expéditeur.
- Colonne de gauche de même largeur (260 px) dans tous les onglets (Mail, Calendrier, Notes, Fichiers,
  Plannings, Blueprint, Messages).

### Corrigé
- Notifications : le bandeau apparaît bien quand l'app est cachée en arrière-plan (il s'ouvrait hors de
  l'écran).
- Recherche : une même personne n'apparaît plus deux fois (fiche contact et annuaire mail).
- Recherche : la liste ne remonte plus toute seule quand on la fait défiler ; elle ne revient en haut
  qu'à la saisie de texte.

## 0.4.2

### Ajouté
- Recherche (Ctrl+Espace) : cours HyperPlanning (matière, enseignant, salle, groupe). Un clic ouvre
  le planning au jour de la séance, séance sélectionnée.
- Recherche : mot-clé de catégorie en tête (`hpp`, `cal`, `msg`, `mail`, `drive`, `sheet`, `doc`,
  `note` et leurs variantes) pour ne chercher que dans cette catégorie.
- Recherche : pastilles. Un mot reconnu (catégorie, groupe / salle / enseignant HPP, action comme
  « nouvelle note », « rdv », « réglages ») devient une pastille ; un clic sur un élément HPP proposé
  en crée une. Plusieurs pastilles HPP : « Ouvrir ensemble » (plannings combinés) et cours communs.
- Recherche : avec une pastille de groupe, les cours et éléments rattachés passent en premier ; un
  clic sur un cours liste toutes ses séances (à venir puis passées).
- Messages : les demandes de chat reçues (conversation d'une personne qui ne t'a jamais écrit)
  apparaissent dans « Demandes de chat », sous le nom de leur auteur, avec un bandeau pour y
  répondre dans Google Chat (Google ne permet pas d'accepter depuis une autre application) et un
  bouton « Actualiser ».

### Modifié
- L'onglet Plannings s'appelle **HyperPlanning** (HPP en abrégé).
- HyperPlanning : ouvert depuis la recherche, un planning s'affiche sur sa prochaine séance et
  l'élément est montré dans le répertoire (type, catégorie dépliée, ligne surlignée).

### Corrigé
- HyperPlanning : la grille ne saute plus quand on change de planning dans le répertoire.

## 0.4.1

### Ajouté
- Plannings : plusieurs plannings affichés ensemble (Ctrl+clic dans la liste pour en ajouter ou en
  retirer). Chaque planning a sa couleur, rappelée par une pastille en haut (clic pour le retirer).
  Un planning de salle s'affiche toujours seul.

### Corrigé
- CI : mise en forme du code (`cargo fmt`).

## 0.4.0

### Ajouté
- Onglet **Plannings** : emplois du temps HyperPlanning de l'école (enseignants, salles,
  promotions, TD / options, regroupements), lus dans une copie locale synchronisée. Même forme et
  mêmes raccourcis que le Calendrier : vues Jour, 3 jours, Semaine, Mois, vue de l'année scolaire,
  colonne de gauche masquable (S).
- Plannings : favoris, choix du type de planning dépliable, bandeau de l'année scolaire ; clic sur
  une séance = détail, clic sur un nom du détail = son planning.
- Plannings : salles libres sur un créneau (capacité minimale, groupes de salles).
- Plannings : demande de réservation d'une salle (cliquer-glisser sur la grille ou « Demander »
  depuis les salles libres), envoyée à l'espace web HyperPlanning.net et validée par un
  administrateur.
- Réglages › HyperPlanning : identifiants, mot de passe protégé par Windows (DPAPI).

## 0.3.55

### Ajouté
- Raccourci global **Ctrl+Maj+K** pour quitter WorkTable (même cachée), réglable dans
  Réglages › Arrière-plan.
- Onglets personnalisés : clic droit sur le logo de la barre → galerie 3 × 3 (créer, renommer,
  émoji ou image, supprimer). Chaque onglet est une galerie de panneaux sur la grille du tableau de
  bord : « + Ajouter un panneau » (bloc-notes, tâches, rappels, planning, quadrillage, mails,
  messages épinglés, fichiers, liens), déplacer, redimensionner, retirer (« × »). Un fichier par
  onglet (`data\custom_tabs`), à partager : un fichier déposé dans ce dossier est importé au
  lancement.
- Bases de jours mis en évidence : chaque quadrillage d'un onglet personnalisé a sa propre base ;
  dans le Calendrier, « Mettre en évidence » permet de choisir les bases (et d'en créer).
- Messages : bouton « 👥 Membres » dans l'en-tête des groupes et bouton « + Ajouter » dans la
  gestion des membres.

### Modifié
- Messages : ouvrir une conversation la relit toujours (nouveaux messages, réactions,
  modifications).

### Corrigé
- Réglages : la saisie d'un nouveau raccourci prend bien la combinaison tapée sous Windows.
- Messages : plus aucune notification (bandeau, son, non-lu) pour mes propres messages, même
  envoyés depuis le téléphone ou le web.

## 0.3.5

### Ajouté
- Mail : lien derrière un mot ou une phrase (🔗 ou Ctrl+K dans l'éditeur).

### Corrigé
- Mail : envoi impossible quand un destinataire avait été choisi dans les suggestions
  (« Nom <adresse>, » : la virgule finale et certains noms étaient refusés).

## 0.3.4

### Ajouté
- Mail : brouillons comme dans Gmail (enregistrement automatique sur l'ordinateur et dans Gmail,
  barre des brouillons pour les reprendre) : un mail en cours d'écriture n'est plus perdu en
  ouvrant autre chose.
- Mail : la rédaction s'ouvre dans une fenêtre au style de la recherche et de la fiche contact
  (fond flouté, carte centrée, Ctrl+Entrée pour envoyer, Échap pour fermer en gardant le brouillon).
- Mail : clic sur un groupe = seulement ses mails, recherchés dans toute la messagerie.
- Messages : les GIF (choisis dans Chat ou envoyés en fichier) s'affichent et s'animent, aussi en
  grand dans la visionneuse.
- Messages : envoi de GIF façon Discord (bouton « GIF » : tendances, recherche GIPHY, favoris).

## 0.3.3

### Ajouté
- Arrière-plan (Windows) : fermer la fenêtre laisse l'app tourner ; raccourci global réglable
  pour la rouvrir ou la cacher (Ctrl+Maj+Espace par défaut), avec une animation élastique ; une
  seule instance (relancer l'app la rouvre) ; bouton « Quitter WorkTable » en haut des Réglages.
- Correcteur d'orthographe (français, anglais) dans tous les champs de saisie : vague rouge sous
  les mots inconnus, corrections au clic droit, dictionnaire personnel.

### Modifié
- Mise à jour : la nouvelle version attend la fermeture de l'ancienne avant de démarrer.

## 0.3.2

### Ajouté
- Tableau de bord : panneau « Quadrillage » (un carré par jour, année scolaire française par
  défaut, dates réglables) ; survol = date, place et événements mis en évidence ; clic sur un
  jour = ce jour dans le calendrier, sans changer sa vue.
- Calendrier : « Mettre en évidence » un événement (son jour est coloré dans le quadrillage).
- Vacances : déclarées depuis le calendrier (clic droit sur un jour ou sa semaine) ou dans
  Réglages › Quadrillage ; affichées comme les week-ends.
- Tableau de bord : panneaux déplaçables (effet aimant) et redimensionnables, rangées toujours
  remplies à 100 % ; disposition par défaut dans les Réglages.
- Réglages : nombre de fichiers du panneau « Fichiers reçus ».
- Messages : création de groupe façon palette (`Ctrl+Espace`) ; renommer, gérer les membres et
  supprimer un groupe.
- Blueprint : mots-clés des events en pilules, recherche du **mot entier** (sans tenir compte des
  majuscules ni des accents).
- Blueprint : annuler / rétablir (`Ctrl+Z`, `Ctrl+Y`), copier / couper / coller des nodes, aussi
  d'un graph à l'autre.
- Blueprint : variables gardées d'une exécution à l'autre (définir, lire, ajouter), « Une fois par
  période », « Attendre », « Calcul », « Comparer des nombres », « Maintenant ».
- Blueprint : rattrapage au lancement des mails non lus reçus app fermée (moins de 24 h) ; journal
  des exécutions réelles et attentes en cours conservés d'un lancement à l'autre ; contenu complet
  des mails (plus seulement l'extrait).
- Blueprint : export et import de graphs (`.json`).
- Prise de notes : note « Guide de WorkTable (README) », le README du projet en lecture seule.
- CI : mise en forme, clippy (avertissements = erreurs), tests et version minimale de Rust à chaque
  push et pull request.

### Modifié
- Boutons « + Nouveau » uniformisés (mail, message, calendrier, notes, Blueprint).
- Blueprint : les champs inutiles selon le choix sont masqués (« Minutes avant », « Dans » /
  « Heure », « Valeur ») ; noms des nodes et largeurs uniformisés.
- Les images des notes sont lues et décodées en arrière-plan (plus de blocage à l'ouverture).
- Les réglages sont enregistrés une fois l'édition finie, plus à chaque image pendant le glisser
  d'un curseur.
- Les versions ne sont plus construites que pour Windows x64.
- Version minimale de Rust : 1.95 (`rust-version`).
- Dépendances : une seule version de html5ever (scraper 0.29) et de la pile de hachage (sha2 0.10).

### Sécurité
- Mise à jour : l'empreinte SHA-256 est désormais obligatoire ; sans elle, rien n'est installé.
- `.gitignore` : tout le dossier `data/` (données personnelles en développement) est ignoré.

## 0.3.1
- Onglet Blueprint : graphs d'automatisation (events mail, message, rendez-vous, rappel ; actions
  notification, tâche, note, rappel, rendez-vous, épingler, favoris, corbeille, groupe, catégorie),
  simulation animée, exécution réelle des graphs actifs, type Objet et « Break data ».
- Heure du titre cliquable dans tous les onglets.

## 0.1.1 et versions précédentes
- Premières versions publiées : tableau de bord, calendrier, mail, messages, notes, fichiers ;
  installeur Windows et mise à jour depuis GitHub.
