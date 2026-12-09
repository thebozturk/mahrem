import os
from collections.abc import Mapping, Sequence
from typing import Literal, TypedDict

__version__: str
DEFAULT_MIN_SCORE: float
DEFAULT_UNCERTAIN_FROM: float

Action = Literal["maskele", "engelle", "uyar", "izin"]
Operator = Literal["etiket", "kısmi", "hash", "sahte"]

class RuleSpec(TypedDict, total=False):
    action: Action
    operator: Operator
    threshold: float
    uncertain_from: float

class Entity:
    """Bulunan bir varlık. Konumlar Python `str` indeksleridir (bitiş hariç)."""

    @property
    def label(self) -> str: ...
    @property
    def start(self) -> int: ...
    @property
    def end(self) -> int: ...
    @property
    def text(self) -> str: ...
    @property
    def score(self) -> float: ...
    @property
    def source(self) -> str: ...

class Replacement:
    """Değiştirilen bir parça. Gerçek değeri içermez; kısmi maske bir kısmını içerir."""

    @property
    def label(self) -> str: ...
    @property
    def placeholder(self) -> str: ...
    @property
    def operator(self) -> Operator: ...
    @property
    def start(self) -> int: ...
    @property
    def end(self) -> int: ...
    @property
    def escaped(self) -> bool: ...
    @property
    def uncertain(self) -> bool: ...

class Finding:
    """Politikanın engellediği ya da uyardığı bir değer. Gerçek değeri içermez."""

    @property
    def label(self) -> str: ...
    @property
    def start(self) -> int: ...
    @property
    def end(self) -> int: ...
    @property
    def uncertain(self) -> bool: ...

class PolicyFileError(ValueError):
    """Politika dosyası geçersiz. İleti listelerdeki değerleri içermez."""

    line: int | None
    column: int | None

class BlockedError(Exception):
    """Politika mesajı engelledi. Oturum değişmedi."""

    findings: list[Finding]

class Masked:
    """Maskelenmiş metin. `str()` LLM'e gidecek metni verir."""

    @property
    def text(self) -> str: ...
    @property
    def replacements(self) -> list[Replacement]: ...
    @property
    def warnings(self) -> list[Finding]: ...

class Rule:
    """Bir etiketin kuralı: eylem, operatör, eşik ve belirsizlik bandının alt sınırı."""

    @property
    def action(self) -> Action: ...
    @property
    def operator(self) -> Operator: ...
    @property
    def threshold(self) -> float: ...
    @property
    def uncertain_from(self) -> float: ...

class Policy:
    """Politika: etiket başına eylem, operatör, eşik ve belirsizlik bandı."""

    def __init__(
        self,
        default: Action = "maskele",
        *,
        operator: Operator = "etiket",
        threshold: float = 0.5,
        uncertain_from: float = 0.3,
        labels: Mapping[str, Action | RuleSpec] | None = None,
        allow: Sequence[str] | None = None,
        deny: Mapping[str, Sequence[str]] | None = None,
    ) -> None: ...
    @staticmethod
    def from_yaml(text: str) -> Policy: ...
    @staticmethod
    def load(path: str | os.PathLike[str]) -> Policy: ...
    @staticmethod
    def preset(name: str) -> Policy: ...
    def rule(self, label: str) -> Rule: ...
    @property
    def default(self) -> Rule: ...
    @property
    def labels(self) -> dict[str, Rule]: ...
    @property
    def allowed(self) -> list[str]: ...
    @property
    def denied(self) -> dict[str, list[str]]: ...

class TagMatch:
    """Yanıtta bulunan bir yer tutucu. Gerçek değeri içermez."""

    @property
    def written(self) -> str: ...
    @property
    def label(self) -> str: ...
    @property
    def number(self) -> int: ...
    @property
    def form(self) -> Literal["canonical", "translated", "malformed"]: ...
    @property
    def resolved(self) -> bool: ...
    @property
    def start(self) -> int: ...
    @property
    def end(self) -> int: ...

class FakeMatch:
    """Yanıtta bulunan, gerçeğiyle değiştirilen bir sahte değer. Gerçek değeri içermez."""

    @property
    def written(self) -> str: ...
    @property
    def label(self) -> str: ...
    @property
    def start(self) -> int: ...
    @property
    def end(self) -> int: ...

class Unmasked:
    """Geri yerleştirilmiş metin. `str()` metni verir; `repr()` değer içermez."""

    @property
    def text(self) -> str: ...
    @property
    def tags(self) -> list[TagMatch]: ...
    @property
    def fakes(self) -> list[FakeMatch]: ...
    @property
    def unresolved(self) -> int: ...

class Ner:
    """İnce ayarlı NER modeli (`mahrem-ai/gliner2.5-mahrem-tr-v1`). Ağa çıkmaz."""

    def __init__(
        self, model_dir: str | os.PathLike[str], onnxruntime: str | os.PathLike[str] | None = None
    ) -> None: ...
    def detect(self, text: str) -> list[Entity]: ...

class Session:
    """Bir sohbetin maskeleme oturumu. Eşleme yalnızca bellekte durur."""

    def __init__(
        self,
        *,
        policy: Policy | str | None = None,
        hash_key: bytes | str | None = None,
        seed: int | None = None,
        ner: Ner | None = None,
    ) -> None: ...
    @property
    def policy(self) -> Policy: ...
    def mask(
        self,
        text: str,
        entities: Sequence[tuple[int, int, str] | tuple[int, int, str, float]] | None = None,
    ) -> Masked: ...
    def unmask(self, text: str) -> Unmasked: ...

def session(
    *,
    policy: Policy | str | None = None,
    hash_key: bytes | str | None = None,
    seed: int | None = None,
    ner: Ner | None = None,
) -> Session: ...
def mask(
    text: str,
    entities: Sequence[tuple[int, int, str] | tuple[int, int, str, float]] | None = None,
    *,
    policy: Policy | str | None = None,
    hash_key: bytes | str | None = None,
    seed: int | None = None,
    ner: Ner | None = None,
) -> Masked: ...
def analyze(text: str, min_score: float = 0.5) -> list[Entity]: ...
def is_valid_tckn(s: str) -> bool: ...
def is_valid_ykn(s: str) -> bool: ...
def is_valid_vkn(s: str) -> bool: ...
def is_valid_iban_tr(s: str) -> bool: ...
def is_valid_card_number(s: str) -> bool: ...
def to_lowercase_tr(s: str) -> str: ...
def to_uppercase_tr(s: str) -> str: ...
