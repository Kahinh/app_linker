---
name: ux-writing
description: Rédaction des textes d'interface d'App Linker en français et en anglais - glossaire, ton, boutons, erreurs, états vides, notifications, infobulles. À charger pour tout texte visible par l'utilisateur, y compris messages d'erreur et notes de version.
---

# Rédaction UX

Glossaire et ton de référence : `docs/design/glossaire.md`. Ne jamais introduire un synonyme d'un terme du glossaire.

## Ton
Calme, précis, bienveillant. Vouvoiement en français. Phrases courtes, voix active, pas de jargon (« processus », « PID », « handle » interdits dans l'UI ; ok dans les logs).

## Patrons
| Élément | Règle | Exemple FR | Exemple EN |
|---|---|---|---|
| Bouton | Verbe + objet | Ajouter une app | Add an app |
| Titre d'état vide | Bénéfice | Vos apps, ensemble | Your apps, together |
| Erreur | Quoi + pourquoi + action | Impossible de lancer Map Traveller : fichier introuvable. Localisez-le pour réactiver le lien. | Couldn't start Map Traveller: file not found. Locate it to restore the link. |
| Confirmation destructive | Préférer **Annuler** (undo) à une boîte de dialogue | Dossier supprimé · Annuler | Folder deleted · Undo |
| Notification | Seulement si action requise | Mise à jour prête. Elle s'installera au prochain démarrage. | Update ready. It will install next time App Linker starts. |
| Infobulle de mode | Une phrase, concrète | Groupe : ouvrir l'une de ces apps ouvre les autres. | Group: opening any of these apps opens the others. |

## Règles
- Majuscule uniquement en début de phrase (pas de Title Case, même en anglais).
- Pas de point final sur boutons, titres, libellés ; point final sur les phrases complètes.
- Nombres et pluriels gérés par la bibliothèque i18n (jamais de « app(s) »).
- FR et EN écrits ensemble, dans la même PR ; prévoir +30 % de longueur pour l'allemand futur.
