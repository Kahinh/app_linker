# Glossaire produit et ton

Référence des termes visibles dans l'interface (skill `ux-writing`). Un concept = un mot, partout (UI, docs, issues). **Statut : figé (v1).**

| Concept | FR | EN | Ne pas dire |
|---|---|---|---|
| Programme géré | App | App | application, logiciel, programme, processus |
| Page web d'un dossier *(Future)* | Lien | Link | site, URL (sauf champ technique) |
| Conteneur d'apps | Dossier | Folder | groupe, profil, règle |
| Mode symétrique | Groupe | Group | réciproque, lié |
| Mode asymétrique | Principal | Main app | maître, parent |
| App qui déclenche en mode Principal | App principale | Main app | — |
| Autres apps du mode Principal | Apps liées | Linked apps | esclaves, enfants, dépendances |
| Arrêt temporaire de la surveillance | Suspendre / Reprendre | Pause / Resume | désactiver (réservé au dossier) |
| Dossier qui ne réagit plus | Désactivé | Off | suspendu |
| App lancée par App Linker | Ouverte par App Linker | Opened by App Linker | — |
| Option `withMain` | Fermer les apps liées avec l'app principale | Close linked apps with the main app | — |
| Option `anyApp` | Fermer une app ferme tout le groupe | Closing any app closes the whole group | — |
| Option `lastTrigger` | Fermer le groupe quand j'ai fermé mes apps | Close the group when I've closed my apps | — |
| Option `never` | Ne jamais fermer automatiquement | Never close automatically | — |
| Fenêtre de navigateur des liens | Fenêtre de liens | Links window | — |
| Navigateur d'un lien | Navigateur (« Par défaut » ou nom du navigateur) | Browser ("Default" or browser name) | — |

## Décisions (issue #52)
- **« Dossier »** est conservé. Il est toujours illustré par une **pile d'icônes d'apps**, jamais par une icône de dossier jaune, pour éviter la confusion avec l'Explorateur.
- Les modes s'appellent **« Groupe »** (⇄) et **« App principale »** (→). Le sélecteur de mode affiche toujours l'icône et une phrase d'exemple concrète, ce qui lève l'ambiguïté « dossier = groupe ».
- **« Apps liées »** désigne les apps ouvertes par l'app principale.
- Validé sur le canevas de maquettes v1 par le porteur du projet.

## Ton
Calme, précis, bienveillant ; vouvoiement ; jamais de jargon système dans l'UI.
