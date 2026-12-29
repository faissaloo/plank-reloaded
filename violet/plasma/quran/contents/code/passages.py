# SPDX-License-Identifier: GPL-3.0-or-later
"""Offline passage lookup. Normalization is limited to the search index."""
import re
import unicodedata
from collections import defaultdict

ARABIC = re.compile('[ء-يٱ]')
ALIASES = str.maketrans('ٱأإآىؤئـ', 'اااايوي ')
MARKS = re.compile('[\u0300-\u036f\u0640\u064b-\u065f\u0670\u06d6-\u06ed]')
NOTES = re.compile(r'\[\d+\]|\(\d+\)')


def normalize(text):
    text = unicodedata.normalize('NFD', NOTES.sub('', text).lower())
    text = MARKS.sub('', text).translate(ALIASES)
    return ' '.join(re.findall(r'\w+', text))


def close(a, b):
    """At most one insertion, deletion, substitution or adjacent swap."""
    if a == b:
        return True
    if len(a) < 4 or abs(len(a)-len(b)) > 1:
        return False
    if len(b) > len(a):
        a, b = b, a
    for i, ch in enumerate(b):
        if a[i] != ch:
            if len(a) != len(b):
                return a[i+1:] == b[i:]
            return a[i+1:] == b[i+1:] or (a[i:i+2] == b[i:i+2][::-1] and a[i+2:] == b[i+2:])
    return True


class Search:
    def __init__(self, book):
        self.chapters = book['chapters']
        self.verses = book['verses']
        self.index = {}

    def build(self, lang):
        by_word = defaultdict(set)
        lines = []
        for i, row in enumerate(self.verses):
            words = normalize(row[lang]).split()
            lines.append(words)
            for word in words:
                by_word[word].add(i)
        self.index[lang] = lines, by_word

    def find(self, query):
        ref = re.fullmatch(r'\s*(\d{1,3})\s*[:：]\s*(\d{1,3})\s*', query)
        if ref:
            s, a = map(int, ref.groups())
            if 1 <= s <= len(self.chapters) and a:
                i = self.chapters[s-1][1] + a-1
                if i < len(self.verses) and self.verses[i][:2] == [s,a]:
                    return [self.result(i, 3, 0)]
            return []
        lang = 2 if ARABIC.search(query) else 3
        q = normalize(query)
        if not q:
            return []
        if lang not in self.index:
            self.build(lang)
        lines, by_word = self.index[lang]
        words = q.split()
        scores = {}
        for name, start in self.chapters:
            if len(q)>=3 and q in normalize(name):
                scores[start] = (-1,0)
        # Use the longest query term as an anchor, then check word order and gaps.
        anchor = max(words,key=len)
        candidates = set()
        for word, hits in by_word.items():
            if anchor in word or close(anchor,word):
                candidates.update(hits)
        if len(words)>1:
            candidates.update(i-1 for i in list(candidates) if i)
        for i in candidates:
            row = lines[i]
            if len(words)>1 and i+1<len(lines) and self.verses[i][0]==self.verses[i+1][0]:
                row = row + lines[i+1]
            for start in range(len(lines[i])):
                j, penalty = start, 0
                for k, term in enumerate(words):
                    for pos in range(j,min(j+(3 if k else 1),len(row))):
                        w = row[pos]
                        if term == w:
                            cost = 0
                        elif len(term)>=3 and term in w:
                            cost = 1
                        elif close(term,w):
                            cost = 2
                        else:
                            continue
                        penalty += cost + 2*(pos-j)
                        j = pos+1
                        break
                    else:
                        break
                else:
                    if penalty <= max(2,len(words)+1):
                        scores[i] = min(scores.get(i,(9999,0)),(penalty,start))
        best = sorted(scores,key=lambda i:(scores[i][0],i))[:60]
        return [self.result(i,lang,scores[i][1]) for i in best]

    def result(self,i,lang,start):
        row = self.verses[i]
        tokens = NOTES.sub('',row[lang]).split()
        offset = max(0,start-3)
        return dict(index=i, ref=f'{row[0]}:{row[1]}', arabic=lang==2,
                    excerpt=('… ' if offset else '')+' '.join(tokens[offset:offset+22]))
