---
layout: default
title: Compatibility
description: CullR’s Windows requirements, photo formats, XMP behavior, and verification status.
permalink: /compatibility/
---

# Compatibility

The maintainer has manually checked opening and viewing photos, star ratings, and color labels in CullR. That check covers the files used in the session. Lightroom Classic import of CullR-written XMP, a full camera and codec matrix, and package installation are outside the scope of that check.

## Windows and file formats

The Windows download targets x64 with Windows 10 build 19045 or later, or Windows 11. CullR opens photos from local folders and attached drives. RAW decoding can vary by camera model and file variant.

| File family | Extensions and requirements |
| --- | --- |
| Camera RAW | ARW, CR3, CR2, NEF, NRW, RAF, RW2, ORF, DNG, PEF, SRW |
| Raster | JPG, JPEG, PNG, WebP, TIF, TIFF, BMP |
| HEIF family | HEIC and HEIF require the Windows HEIF and HEVC extensions. AVIF requires the Windows AV1 extension. |

Grid, Loupe, Compare, search, filters, and metadata editing are part of the Windows app. CullR does not offer photo development, crop or retouch tools, cloud sync, or macOS and Linux downloads.

## XMP and Lightroom Classic

CullR writes metadata to `<basename>.xmp` beside each photo. The sidecar stores ratings, color labels, text metadata, and keywords. CullR keeps photo files intact during metadata edits. A RAW and JPEG with the same folder and basename share one sidecar.

| Workflow | What to expect |
| --- | --- |
| Proprietary RAW handoff | Ratings, standard color labels, titles, captions, and keywords are intended to transfer through XMP sidecars. Import into Lightroom Classic remains unverified end to end. |
| JPEG, TIFF, PNG, DNG, and HEIC | Lightroom Classic generally reads embedded metadata for these formats. CullR writes companion sidecars, so automatic handoff should not be expected. |
| Pick and reject flags | CullR stores these in its own XMP namespace. Lightroom Classic does not import them. |
| Existing Camera Raw settings | CullR uses a field-level merge designed to preserve unrelated settings in existing sidecars. Verify the Lightroom result with disposable copies. |

See the [Adobe Lightroom Classic metadata documentation](https://helpx.adobe.com/lightroom-classic/desktop/organize-photos-in-lightroom-classic/metadata-basics-actions.html) for Lightroom sidecar and embedded metadata behavior.

The XMP workflow is file-based. CullR has no direct connection to a Lightroom catalog. For a handoff trial, use copies of a few proprietary RAW files and their existing sidecars, wait for CullR’s **XMP synced** status, then check the metadata after import.

{% if site.github.repository_url and site.github.repository_url != empty %}
[Windows QA and Lightroom verification checklist]({{ site.github.repository_url }}/blob/main/docs/QA.md#lightroom-classic)
{% endif %}
