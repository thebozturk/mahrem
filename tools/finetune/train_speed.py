# /// script
# requires-python = ">=3.12,<3.13"
# dependencies = [
#     "torch==2.15.0",
#     "transformers==5.26.0",
#     "gliner2==2.2.0",
#     "peft==0.22.0",
# ]
# ///
"""Ön deneme (karar 0018, A adımı): GLiNER2.5 KVKK TR bu makinede ne hızda eğitilir?

    uv run --script tools/finetune/train_speed.py <cpu|cpu-lora|mps> <çıktı-dizini> [adım]

Kalıp cümlelerle rastgele, küçük bir sentetik küme kurulur; altın sete ve zor
örneklere dokunulmaz. Birkaç adım eğitilir, adım başına süre yazılır. Model
kaydedilmez; kalite ölçülmez.
"""

import random
import sys
import time

MODEL = "newmindai/gliner2.5-kvkk-tr-v2"
REVISION = "ed6f23e310bb3353df2ef6d8ba8f54c6be8daf88"

NAMES = ["Ayşe Kaya", "Mehmet Demir", "Zeynep Arslan", "Burak Çelik", "Elif Şahin", "Can Öztürk"]
CITIES = ["Kadıköy/İstanbul", "Çankaya/Ankara", "Konak/İzmir", "Nilüfer/Bursa"]
ORGS = ["Marmara Sigorta", "Ege Lojistik", "Anadolu Hastanesi", "Toros Yazılım"]
HEALTH = ["diyabet", "astım", "migren", "hipertansiyon"]
TEMPLATES = [
    "Merhaba, ben {kişi}. {kurum} ile ilgili başvurum için {adres} adresine yazıyorum.",
    "{kişi} beyin raporunda {sağlık} yazıyor, {kurum} poliçesi kapsamında değerlendirilsin.",
    "Sayın {kişi}, {adres} adresindeki şubemize randevunuz oluşturuldu. {kurum}",
    "{kurum} çalışanı {kişi} için izin talebi: {sağlık} nedeniyle iki gün.",
]
LABELS = {"kişi": "ad soyad", "adres": "adres", "kurum": "şirket adı", "sağlık": "hastalık"}


def examples(n: int, rng: random.Random):
    from gliner2.training.data import create_entity_example

    out = []
    for _ in range(n):
        values = {
            "kişi": rng.choice(NAMES),
            "adres": rng.choice(CITIES),
            "kurum": rng.choice(ORGS),
            "sağlık": rng.choice(HEALTH),
        }
        text = " ".join(rng.choice(TEMPLATES).format(**values) for _ in range(rng.randint(2, 6)))
        entities = {LABELS[k]: [v] for k, v in values.items() if v in text}
        out.append(create_entity_example(text, entities))
    return out


def main(mode: str, out_dir: str, steps: int) -> None:
    import torch
    from gliner2 import AutoExtractor
    from gliner2.training.config import TrainingConfig
    from gliner2.training.trainer import ExtractorTrainer

    if mode == "mps":
        # gliner2 yalnızca CUDA ya da CPU seçer; deneme için MPS'e yamalanır.
        def setup(self):
            self.device = torch.device("mps")
            self.is_distributed = False
            self.config.fp16 = self.config.bf16 = False
            self.model.to(self.device)
            self.model.float()

        ExtractorTrainer._setup_device = setup

    model = AutoExtractor.from_pretrained(MODEL, revision=REVISION)
    data = examples(steps * 8 + 16, random.Random(0))
    config = TrainingConfig(
        output_dir=out_dir,
        max_steps=steps,
        batch_size=8,
        eval_strategy="no",
        save_best=False,
        num_workers=0,
        pin_memory=False,
        logging_steps=10,
        use_lora=mode == "cpu-lora",
        fused_optimizer=False,
    )
    trainer = ExtractorTrainer(model, config)
    t0 = time.perf_counter()
    trainer.train(train_data=data)
    sec = (time.perf_counter() - t0) / steps
    words = sum(len(e.text.split()) for e in data) / len(data)
    print(
        f"{mode}: {steps} adım, batch 8, örnek başına ~{words:.0f} sözcük; adım başına {sec:.2f} sn"
    )


if __name__ == "__main__":
    if len(sys.argv) not in (3, 4) or sys.argv[1] not in ("cpu", "cpu-lora", "mps"):
        sys.exit(__doc__)
    main(sys.argv[1], sys.argv[2], int(sys.argv[3]) if len(sys.argv) == 4 else 30)
