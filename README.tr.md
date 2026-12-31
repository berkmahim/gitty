# Gitty

macOS, Linux ve Windows için Rust ve Tauri ile yazılmış bir Git istemcisi. [English](README.md)

![Commit grafiği](docs/graph.jpg)

İki farkı var:

- **Workspace.** Şirket ve kişisel depolarını ayrı tut. Her workspace'in kendi depo listesi, commit adı ve e-postası, GitHub hesabı olur.
- **Yalnızca depo değil, klasör de açılır.** Git deposu olmayan bir klasörü aç; Gitty altındaki bütün depoları bulur, her birinin dalını ve değişiklik sayısını gösterir, dosyalarda gezinmeni sağlar. Hepsini tek seferde fetch, pull veya push edebilirsin.

![Dört depo içeren bir klasör](docs/folder.jpg)

## Kurulum

[Releases](https://github.com/berkmahim/gitty/releases) sayfasından sistemine uygun dosyayı indir. [Git](https://git-scm.com) gerekir. Pull request'ler için ayrıca [GitHub CLI](https://cli.github.com) kurup `gh auth login` ile giriş yap.

Paketler ücretli bir sertifikayla imzalı değil. macOS ilk açılışı engellerse Sistem Ayarları, Gizlilik ve Güvenlik bölümünden "Yine de Aç"ı seç. Windows uyarırsa "Ek bilgi", ardından "Yine de çalıştır"ı seç.

Özelliklerin tam listesi, kısayollar ve kaynaktan derleme için [İngilizce README](README.md).
