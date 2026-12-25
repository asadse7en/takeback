import os, sys, json, zipfile
from collections import Counter

IMG = {".jpg",".jpeg",".png",".heic",".heif",".gif",".webp",".bmp",".tif",".tiff",".avif",
       ".dng",".raw",".cr2",".cr3",".nef",".arw"}
VID = {".mp4",".mov",".m4v",".avi",".mkv",".3gp",".webm",".wmv",".mpg",".mpeg",".mts",".m2ts",".mp",".mv"}

def files(path):
    """Yields (folder, filename, size, read_function)."""
    if zipfile.is_zipfile(path) and path.lower().endswith(".zip"):
        z = zipfile.ZipFile(path)
        for i in z.infolist():
            if not i.is_dir():
                d, n = os.path.split(i.filename)
                d = d.removeprefix("Takeout").strip("/")
                yield d, n, i.file_size, lambda i=i: z.read(i)
    else:
        root = os.path.abspath(path)
        if os.name == "nt" and not root.startswith("\\\\"):
            root = "\\\\?\\" + root   # allow long paths
        for d, _, names in os.walk(root):
            rel = os.path.relpath(d, root).replace("\\", "/")
            rel = "" if rel == "." else rel
            for n in names:
                p = os.path.join(d, n)
                def read(p=p):
                    with open(p, "rb") as f:
                        return f.read()
                yield rel, n, os.path.getsize(p), read

paths = sys.argv[1:] or [input("Folder or zip path: ").strip('" ')]
count, ext_count = Counter(), Counter()
images, videos, size = Counter(), [], 0

for path in paths:
    if not os.path.exists(path):
        sys.exit(f"Not found: {path}")
    for folder, name, bytes_, read in files(path):
        stem, ext = os.path.splitext(name)
        ext = ext.lower()
        key = folder.lower()
        ext_count[ext or "(none)"] += 1
        size += bytes_
        if ext in IMG:
            count["Images"] += 1
            images[key, stem.lower()] += 1
        elif ext in VID:
            count["Videos"] += 1
            videos.append((key, stem.lower(), name.lower(), ext))
        elif ext == ".json":
            try:
                data = json.loads(read())
                sidecar = "photoTakenTime" in data
                count["JSON (media sidecar)" if sidecar else "JSON (album/other)"] += 1
            except Exception:
                count["JSON (unreadable)"] += 1
        else:
            count["Other"] += 1

# Live/motion photo: image + video with the same name in the same folder
for key, stem, name, ext in videos:
    if ext not in {".mov", ".mp4", ".mp", ".mv"}:
        continue
    for k in ((key, stem), (key, name)):
        if images[k] > 0:
            images[k] -= 1
            count["Live photo pairs"] += 1
            break

print(f"\nTotal files: {sum(ext_count.values())}  ({size / 1024**3:.2f} GB)")
for k, v in sorted(count.items()):
    print(f"{k:25}{v}")
print("\nBy extension:")
for k, v in ext_count.most_common():
    print(f"{k:10}{v}")