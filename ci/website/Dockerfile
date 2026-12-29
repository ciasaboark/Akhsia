# The website's build environment: MkDocs and what it needs, at the exact versions of requirements.txt.
#
# It is apart from the Linux build image, so that a change here does not rebuild that one and start its build cache anew.
FROM python:3.13-slim-trixie

COPY requirements.txt /tmp/requirements.txt
RUN pip install --no-cache-dir --require-hashes -r /tmp/requirements.txt && rm /tmp/requirements.txt

ENV PYTHONDONTWRITEBYTECODE=1 NO_MKDOCS_2_WARNING=1
