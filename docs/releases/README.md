# Release banners

The [release workflow](../../.github/workflows/release.yml) adds a banner
above the changelog link when it creates a GitHub release draft. It uses
the artwork from the release tag. Keep the image line when editing the
draft.

| Tag example | Banner | Rule |
| --- | --- | --- |
| `v1.0.0` | Major | Minor and patch are both zero |
| `v0.5.0` | Minor | Minor is nonzero and patch is zero |
| `v0.5.1` | Patch | The patch is nonzero |

Prerelease and build suffixes do not affect the choice. For example,
`v1.0.0-rc.1` uses the major banner.

To add a banner by hand, copy the line under it and replace `TAG` with
the full release tag, including the leading `v`.

![Islet major update](major.webp)

```md
![Islet major update](https://raw.githubusercontent.com/flxnsee/islet/TAG/docs/releases/major.webp)
```

![Islet minor update](minor.webp)

```md
![Islet minor update](https://raw.githubusercontent.com/flxnsee/islet/TAG/docs/releases/minor.webp)
```

![Islet patch update](patch.webp)

```md
![Islet patch update](https://raw.githubusercontent.com/flxnsee/islet/TAG/docs/releases/patch.webp)
```

In [CHANGELOG.md](../../CHANGELOG.md), use a relative path below the
version heading. For example, a minor release uses this line.

```md
![Islet minor update](docs/releases/minor.webp)
```
