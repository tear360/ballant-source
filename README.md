<picture>
	<source media="(prefers-color-scheme: dark)" srcset="assets/readme/banner-dark.png">
	<img alt="Ballant" src="assets/readme/banner-light.png" width="100%">
</picture>

<p align="center">
	<img alt="Ballant" src="assets/readme/icon.png" width="80">
</p>

<h1 align="center">Ballant</h1>

<p align="center">
	Un launcher Minecraft complet, basé sur Modrinth App, avec ses propres fonctionnalités : comptes hors ligne, instances Bedrock, skins et hébergement de serveurs.
</p>

## Télécharger

Les versions sont disponibles dans les [releases GitHub](https://github.com/tear360/ballant-source/releases/latest).

Installateur Windows : `Ballant_<version>_x64-setup.exe`.

## Fonctionnalités

### Instances Minecraft Java

- Crée et gère des instances Fabric, Forge, NeoForge, Quilt et Vanilla.
- Installe des mods, des modpacks, des shaders et des resource packs depuis Modrinth.
- Gère les versions de Java et de Minecraft automatiquement.
- Lance et suit le statut des instances en jeu.

### Instances Minecraft Bedrock

- Crée une instance Bedrock dédiée à côté de tes instances Java.
- Recherche et installe des addons CurseForge (resource packs et behavior packs) depuis une page de parcours identique à celle des mods.
- Ajoute les addons automatiquement au jeu, liste les addons installés et permet de les retirer.
- Utilise l'API CurseForge officielle, puis un relais public si nécessaire.
- Se marque comme Bedrock dans l'interface et masque les onglets inutiles (logs, fichiers).

### Comptes et personnalisation

- Comptes hors ligne en plus des comptes Microsoft.
- Bibliothèque de skins : parcours, skins hors ligne, import et tri.
- Rich Presence Discord pour afficher le jeu en cours.

### Hébergement de serveurs

- Héberge un serveur Minecraft sur ton PC : Vanilla, Paper, Purpur, Spigot, Fabric et Forge.
- Installe le serveur et Java automatiquement, et partage une adresse prête à l'emploi.
- Crée automatiquement une adresse publique via un tunnel, avec un sous-domaine du type `nom.chorizo.dpdns.org`.
- Démarre, arrête et redémarre le serveur, avec console en direct et envoi de commandes.
- Liste les joueurs connectés et affiche les logs.
- Éditeur de fichiers intégré : modifier, importer, créer, renommer et supprimer des fichiers.
- Installe des mods et des plugins depuis Modrinth sur le serveur.

### Mises à jour

- Détection des nouvelles versions et mise à jour depuis GitHub.

## Développement

Prérequis : Node.js, pnpm et la toolchain Rust.

```bash
pnpm install
pnpm app:dev
```

Le lanceur desktop est dans `apps/app`, son interface est dans `apps/app-frontend`.

## Licence et mentions

Ballant n'est pas affilié à Modrinth ni à Mojang.

All packages in this repository are licensed under their respective licenses. See the [copying guidelines](COPYING.md) for details, including restrictions on Modrinth branding.
