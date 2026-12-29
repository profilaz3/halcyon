#!/usr/bin/env python3
"""Verify reviewed immutable artifacts before publication; never rebuild."""
import argparse
import json
from pathlib import Path
import sys
from qualify import promotion
from bundle_contract import digest
from runtime_compatibility import POLICY
ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'packaging'))
from version_policy import verify_main_package

# Already published bytes, retained solely for APT metadata renewal. This is
# deliberately independent of distribution.json and candidate-supplied policy.
# New artifacts must pass verify() with the current policy and fresh approval.
PUBLISHED_RELEASES = {
    'da970af20460bebf26c437f7ace2b3f2cea2153a16473b94c8b2849fedd0076f': {
        'release': '0.9.9',
        'policy': 'cosmic-1.10-1.11-1.12-startup-v7',
        'approval_sha256': '4a322d3e13fc5942b08667828765b6565adf1923f10249e299a00616c0f76be1',
    },
    '257ac80791f73451e64da0faef6f6fcc72cd3ddcdf34c995f48bf54df0067914': {
        'release': '0.9.8',
        'policy': 'cosmic-1.10-1.11-1.12-startup-v7',
        'approval_sha256': '8944c5307072dab944ae4e7e3ab7a2acefc377b407e0b992f1b4cb6ffb69b5cd',
    },
    'b0c050192edf94b7f440e5131b82b8657aa5adefcd0ca82f7c1ed8edc24fee88': {
        'release': '0.9.7',
        'policy': 'cosmic-1.10-1.11-1.12-startup-v7',
        'approval_sha256': 'e60181296ee4b1d882de883d3e561035a0fba53d515b5e22d9ec18f7bdd7e547',
    },
    '731fdf80b57fe8b89be19e3eb699363cf62a7e2a0259edab70e22a59c75c316c': {
        'release': '0.9.5',
        'policy': 'cosmic-1.10-1.11-1.12-startup-v7',
        'approval_sha256': '63bc81d396be066d4ca740fc630e189b173845f886c563ba674b99217da4a855',
    },
    '61313c0312c4d09fb6a2fb9365c80b9bda8e0ba6730b8d8c29f2bea2a9b26e50': {
        'release': '0.9.0',
        'policy': 'cosmic-1.10-1.11-1.12-startup-v7',
        'approval_sha256': 'ddc99301415a28695486a64c8b8d12b63e02344b908449bee0a33c450f853d52',
    },
    'efa90c616031367813d6ff89c63aa13ced94ac4baea7a39e2eb51367ff645cf0': {
        'release': '0.8.5',
        'policy': 'cosmic-1.10-1.11-startup-v5',
        'approval_sha256': '9a012f22c2709e47451de2c9ee0d0f37436e8d5d9371f13f84ddc80dfe1cdfe6',
    },
    'df96f77062651aa0efe7b74c7cccb645930e269ca3813632da72701dedb320f8': {
        'release': '0.8.0',
        'policy': 'cosmic-1.10-1.11-startup-v5',
        'approval_sha256': '0e1e398383525f0ef11cbf5ad1c69caddfebde5cd5fbd743572af967961f41a4',
    },
    '52ce0d67d894ee8f012050c76e49a0b407b005bce2bf692bcc54d8adebdbccd5': {
        'release': '0.7.8',
        'policy': 'cosmic-1.10-1.11-startup-v5',
        'approval_sha256': '6a46a7134adc0a4b40fe7970b69b8a37a8ccdecf0e57ebbc4a06cb3eb9066d7e',
    },
    '5e38bf9462899f5a1b7f6d2a25ab567b914eb18d4f4ffbdd28c349683d18baba': {
        'release': '0.7.6',
        'policy': 'cosmic-1.10-1.11-startup-v5',
        'approval_sha256': '6b76161a696460e71fa6bd3b0f11ea4ae9b8f94403ed15a8a438a98e497e9235',
    },
    '70a4ff5332aae64b0c953e17c090ceaf63dbc21222e91789fa315eef25d8dfd3': {
        'release': '0.7.5',
        'policy': 'cosmic-1.10-1.11-startup-v5',
        'approval_sha256': 'e75a7fb724ea93a6d79bbfb464a74026e5c3a72640cf186317448c2f78546030',
    },
    '3f5f7e365b552dd75181407b5b88f3eb18f612c205965714d7fa6ce574d32004': {
        'release': '0.7.0',
        'policy': 'cosmic-1.10-1.11-startup-v5',
        'approval_sha256': 'fb88cab9c60552290d72b08f9a4912c02539469579a8ec162f3d376b581d2dec',
    },
    '6f1a3cef1aa18d7fb8c00d58ae6ad926e22182ac7582feb29750333ef9b88e5a': {
        'release': '0.6.5',
        'policy': 'cosmic-1.10-1.11-startup-v5',
        'approval_sha256': '1205345940da7f78953ce92c90fa8473a2c4a3458e2a6a8d272cf528122db7da',
    },
    '480daf65daedae641a87aedc02dc126b1a8747804f0de9d35fa08cd6e1840331': {
        'release': '0.6.1',
        'policy': 'cosmic-1.10-1.11-startup-v5',
        'approval_sha256': 'fb73f97886cc358fa503d3be9fd1404054d5f14bed5f8aaff7b629c4c69fc7bb',
    },
    '8f732a392317701d7fdcc1a36019ee8c10ba75be2a2676f6bbcd76f282803724': {
        'release': '0.6.0',
        'policy': 'cosmic-1.10-1.11-startup-v5',
        'approval_sha256': '95f30463de1820de5f4e3296fce2b9e1fe7226e47bff7d62d5111aecf2b3f397',
    },
    '123f91a8e0ca47c617ce69663ec0979c52396dddd6dc20dcde8a057b0b72b2e0': {
        'release': '0.5.6',
        'policy': 'cosmic-1.10-1.11-startup-v4',
        'approval_sha256': '79262586cd2784d4f7c9bd5431e8763adc583f06cb8de1ce7c569dc9fc2b7088',
    },
    '5b6fcabfe19fc620bd7d42b8f9774c98c1619732c35ecb7de15840c899a17365': {
        'release': '0.5.5',
        'policy': 'cosmic-1.10-1.11-startup-v4',
        'approval_sha256': '19d84b905891128173ce1feaed96ec3144a1394afb4b29ffb37089f32c55f55f',
    },
    'e3d6d14e4a4073fdf8956ed8558f75471a72009bc6b5dced7562439664403c5d': {
        'release': '0.5.0',
        'policy': 'cosmic-1.10-1.11-startup-v4',
        'approval_sha256': 'd867d30274873679226d01b41c11a2a58d7751c83fa804df6b846513e1bc440c',
    },
    '3f1e2bf222da9c0f80b4e652be3927a49f1bfc2faa930a3a6b279dfe67b09e56': {
        'release': '0.4.1',
        'policy': 'cosmic-1.10-1.11-startup-v3',
        'approval_sha256': 'fa92f7f826a80f16a525738b58fb5632d0f4dd665a90ff7efd1a1f913b784951',
    },
    '7b06a2331dbf250ba7e8d6a91ac8c2851569c57b5e7ea37624621daa1291c7a8': {
        'release': '0.4.0',
        'policy': 'cosmic-1.10-1.11-startup-v3',
        'approval_sha256': '705e5f66b5f04cd25e8841f0616029652c52b09fac8f09536234bf7df8e951d7',
    },
    '6e5facd7eb8cf5cda71d57022ee8f33728148ba102229d66e20c8d8ed4827351': {
        'release': '0.3.0',
        'policy': 'cosmic-1.10-1.11-startup-v2',
        'approval_sha256': '0d9ffca4e176200818a7a7ea5be2b8edce0d017369c50797b4afdbee668e12c3',
    },
    'ea237af6b49635dcb9f0fe03e1523df6aaf66fd332a2729c8a335b8d82cff292': {
        'release': '0.2.5',
        'policy': 'cosmic-1.10-1.11-startup-v1',
        'approval_sha256': '563ac8ecc85fb1d6f29e66e062c7d88393d2cdc67002c05785d42a798eb0e5ab',
    },
}


def verify_published(root, expected):
    """Renew immutable historical publications without admitting new old-policy bytes."""
    published = PUBLISHED_RELEASES.get(expected)
    if published is None:
        return verify(root, expected)
    manifest = root/'release-manifest.json'
    if digest(manifest) != expected:
        raise ValueError('reviewed_manifest_digest_mismatch')
    data = json.loads(manifest.read_bytes())
    if (data.get('format') != 'halcyon-release' or data.get('version') != 1
            or data.get('release') != published['release']
            or data.get('compatibility_policy') != published['policy']):
        raise ValueError('published_release_identity_mismatch')
    artifacts(root, data)  # The pinned manifest binds every package/source/evidence byte.
    if digest(root/'approval.json') != published['approval_sha256']:
        raise ValueError('published_release_approval_mismatch')
    return data


def verify(root, expected):
    manifest=root/'release-manifest.json'
    if digest(manifest)!=expected:raise ValueError('reviewed_manifest_digest_mismatch')
    data=json.loads(manifest.read_bytes())
    if data.get('format')!='halcyon-release' or data.get('version')!=1 or data.get('release')=='0.2.0':
        raise ValueError('release_manifest_invalid')
    package, main = artifacts(root,data)
    if data.get('compatibility_policy') == POLICY['id']:
        verify_main_package(ROOT, root/main, data['release'])
        from practical_release import verify as verify_practical
        verify_practical(root,data,expected)
        return data
    if data.get('compatibility_policy') is not None: raise ValueError('unknown_release_policy')
    verify_main_package(ROOT, root/main, data['release'])
    promotion(root/package,root/'native-evidence',root/'approval.json',root/main)
    return data

def artifacts(root,data):
    kinds=set()
    for name,record in data['artifacts'].items():
        if Path(name).name!=name or digest(root/name)!=record['sha256']:raise ValueError('artifact_mismatch')
        kinds.add(record['kind'])
    bundled = data.get('packaging') == 'bundled-islands'
    required = {'main-deb', 'corresponding-source'} | (set() if bundled else {'islands-deb'})
    if not required <= kinds: raise ValueError('release_incomplete')
    main = [name for name, record in data['artifacts'].items() if record['kind'] == 'main-deb']
    if len(main) != 1:
        raise ValueError('exact_main_package_required')
    package = data['islands_package']
    if bundled:
        if package != main[0] or 'islands-deb' in kinds:
            raise ValueError('bundled_companion_must_be_in_main')
    elif data['artifacts'][package]['kind'] != 'islands-deb':
        raise ValueError('wrong_companion')
    return package, main[0]


if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--artifacts',type=Path,required=True);p.add_argument('--manifest-sha256',required=True)
    a=p.parse_args()
    try:verify(a.artifacts,a.manifest_sha256)
    except (OSError,ValueError,KeyError,TypeError):sys.exit('Release blocked: immutable artifacts or reviewed native evidence incomplete')
