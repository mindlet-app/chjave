#!/bin/sh
# A GitHub of straw, for the tests: the few answers Chjave asks `gh` for,
# from a folder. $FAKE_HUB holds OWNER/NAME.git, one file per invitation,
# and `calls`, everything that was asked. $FAKE_LOGIN is who asks.
echo "$FAKE_LOGIN $*" >>"$FAKE_HUB/calls"
missing() {
    echo "gh: Not Found (HTTP 404)" >&2
    exit 1
}

case "$1" in
config)
    echo https
    exit
    ;;
repo) # repo create OWNER/NAME --private …
    [ "$4" = --private ] || missing
    git init -q --bare -b main "$FAKE_HUB/$3.git"
    [ "$5" = --description ] && echo "$6" >"$FAKE_HUB/$3.git/about"
    exit
    ;;
esac

endpoint=$2
method=GET
if [ "$2" = --method ]; then
    method=$3
    endpoint=$4
fi
case "$endpoint" in
user)
    [ -n "$FAKE_LOGIN" ] || missing
    echo "$FAKE_LOGIN"
    ;;
user/orgs) echo aurore-studio ;;
user/repository_invitations)
    comma=
    printf '['
    for file in "$FAKE_HUB"/invitations/*; do
        [ -f "$file" ] || continue
        read -r repository from to <"$file"
        [ "$to" = "$FAKE_LOGIN" ] || continue
        # What Chjave wrote on the page of the repository, if it made it.
        about=$(cat "$FAKE_HUB/$repository.git/about" 2>/dev/null)
        printf '%s{"id":%s,"repository":{"full_name":"%s","private":true,"description":"%s"},"inviter":{"login":"%s"},"expired":false}' \
            "$comma" "${file##*/}" "$repository" "$about" "$from"
        comma=,
    done
    echo ']'
    ;;
user/repository_invitations/*)
    rm "$FAKE_HUB/invitations/${endpoint##*/}" 2>/dev/null || missing
    ;;
repos/*/collaborators/*)
    [ "$method" = PUT ] && [ "${endpoint##*/}" != nobody ] || missing
    repository=${endpoint#repos/}
    mkdir -p "$FAKE_HUB/invitations"
    count=$(find "$FAKE_HUB/invitations" -type f | wc -l)
    echo "${repository%/collaborators/*} $FAKE_LOGIN ${endpoint##*/}" \
        >"$FAKE_HUB/invitations/$((count + 1))"
    ;;
repos/*)
    [ -d "$FAKE_HUB/${endpoint#repos/}.git" ] || missing
    echo true
    ;;
*) missing ;;
esac
