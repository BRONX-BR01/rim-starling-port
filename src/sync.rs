//! Estado do Kaiju que o servidor manda para os clientes (anexo sincronizado da entidade).
//! O cliente nao ve a IA: so ve este resumo mais a posicao, e o resto (marcha, tempo do golpe,
//! recuo, morte) ele calcula sozinho, como o original faz a partir da entidade.

use mod_api::{
    AttachmentDescriptor, AttachmentError, AttachmentKey, AttachmentSyncCodec, Registrar, Tag,
};

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct KSync {
    /// Ataque em curso (0 = nenhum).
    pub attack: i32,
    /// Sobe a cada comeco/fim de ataque: o cliente marca a idade nesse instante.
    pub seq: i32,
    /// 0 andando, 1 nadando, 2 emergindo, 3 cambaleando.
    pub state: i32,
    pub enraged: bool,
    pub dead: bool,
    /// Sobe a cada pancada recebida (recuo).
    pub hurt_seq: i32,
    /// Hitstop: contador << 5 | ticks de congelamento (ver `combat::Freeze`).
    pub stop: i32,
    /// `DATA_FLYING` do Otachi.
    pub flying: bool,
}

const CODEC: AttachmentSyncCodec<KSync> = AttachmentSyncCodec {
    encode: |v, _, _| {
        Ok(Some(
            [
                ("a".into(), Tag::Int(v.attack)),
                ("q".into(), Tag::Int(v.seq)),
                ("s".into(), Tag::Int(v.state)),
                ("f".into(), Tag::Int(v.enraged as i32 | ((v.dead as i32) << 1) | ((v.flying as i32) << 2))),
                ("h".into(), Tag::Int(v.hurt_seq)),
                ("p".into(), Tag::Int(v.stop)),
            ]
            .into(),
        ))
    },
    decode: |t, _| {
        let int = |k: &str| match t.get(&k.into()) {
            Some(Tag::Int(n)) => Ok(*n),
            _ => Err(AttachmentError::Decode),
        };
        let flags = int("f")?;
        Ok(KSync {
            attack: int("a")?,
            seq: int("q")?,
            state: int("s")?,
            enraged: flags & 1 != 0,
            dead: flags & 2 != 0,
            hurt_seq: int("h")?,
            stop: int("p").unwrap_or(0),
            flying: flags & 4 != 0,
        })
    },
};

pub fn register(r: &mut dyn Registrar) -> Option<AttachmentKey<KSync>> {
    r.register_attachment_type(
        AttachmentDescriptor::new("rim:kaiju_state", KSync::default).sync(CODEC),
    )
    .ok()
}

/// Estado do Jaeger que o servidor manda para os clientes.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct JSync {
    /// Acao em curso (id do `JaegerAction`, 0 = nenhuma).
    pub action: i32,
    /// Sobe a cada comeco/fim de acao: o cliente marca a idade nesse instante.
    pub seq: i32,
    /// bit 1 frenagem, 2 EMP, 4 ligado, 8 montando, 16 morto, 32 recarga rapida.
    pub flags: i32,
    /// Direcao do desvio (0 frente, 1 tras, 2 e 3 lados).
    pub dodge: i32,
    /// Sobe a cada pancada recebida.
    pub hurt_seq: i32,
    /// Corrida (0..100) = quanto o piloto manda correr.
    pub run: i32,
    /// Hitstop: contador << 5 | ticks de congelamento (ver `combat::Freeze`).
    pub stop: i32,
}

const JCODEC: AttachmentSyncCodec<JSync> = AttachmentSyncCodec {
    encode: |v, _, _| {
        Ok(Some(
            [
                ("a".into(), Tag::Int(v.action)),
                ("q".into(), Tag::Int(v.seq)),
                ("f".into(), Tag::Int(v.flags)),
                ("d".into(), Tag::Int(v.dodge)),
                ("h".into(), Tag::Int(v.hurt_seq)),
                ("r".into(), Tag::Int(v.run)),
                ("p".into(), Tag::Int(v.stop)),
            ]
            .into(),
        ))
    },
    decode: |t, _| {
        let int = |k: &str| match t.get(&k.into()) {
            Some(Tag::Int(n)) => Ok(*n),
            _ => Err(AttachmentError::Decode),
        };
        Ok(JSync {
            action: int("a")?,
            seq: int("q")?,
            flags: int("f")?,
            dodge: int("d")?,
            hurt_seq: int("h")?,
            run: int("r")?,
            stop: int("p").unwrap_or(0),
        })
    },
};

pub fn register_jaeger(r: &mut dyn Registrar) -> Option<AttachmentKey<JSync>> {
    r.register_attachment_type(
        AttachmentDescriptor::new("rim:jaeger_state", JSync::default).sync(JCODEC),
    )
    .ok()
}

/// O que o modelo gigante do Kaiju precisa e que so o servidor sabe: a passada (`GiantGait`),
/// a ultima pancada forte (`GiantStruck`), os membros perdidos e se esta caçando.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct GSync {
    /// `GiantGait::snapshot` (o primeiro valor e o tick do servidor).
    pub gait: Vec<f64>,
    /// Tick do servidor da ultima pancada forte, forca e lado.
    pub struck_at: i32,
    pub struck_power: f32,
    /// `lostParts` (bits dos membros perdidos).
    pub lost: i32,
    /// bit 1 `isAggressive` (tem alvo), bit 2 `bleeding`.
    pub flags: i32,
}

impl GSync {
    /// Igual ignorando o tick (parado, a passada nao muda e nao precisa reenviar).
    pub fn same(&self, o: &GSync) -> bool {
        self.struck_at == o.struck_at
            && self.struck_power == o.struck_power
            && self.lost == o.lost
            && self.flags == o.flags
            && self.gait.len() == o.gait.len()
            && self.gait.iter().skip(1).zip(o.gait.iter().skip(1)).all(|(a, b)| a == b)
    }
}

const GCODEC: AttachmentSyncCodec<GSync> = AttachmentSyncCodec {
    encode: |v, _, _| {
        Ok(Some(
            [
                ("g".into(), Tag::LongArray(v.gait.iter().map(|d| d.to_bits() as i64).collect())),
                ("t".into(), Tag::Int(v.struck_at)),
                ("p".into(), Tag::Float(v.struck_power.to_bits())),
                ("l".into(), Tag::Int(v.lost)),
                ("f".into(), Tag::Int(v.flags)),
            ]
            .into(),
        ))
    },
    decode: |t, _| {
        let int = |k: &str| match t.get(&k.into()) {
            Some(Tag::Int(n)) => Ok(*n),
            _ => Err(AttachmentError::Decode),
        };
        let gait = match t.get(&"g".into()) {
            Some(Tag::LongArray(a)) => a.iter().map(|b| f64::from_bits(*b as u64)).collect(),
            _ => return Err(AttachmentError::Decode),
        };
        let power = match t.get(&"p".into()) {
            Some(Tag::Float(b)) => f32::from_bits(*b),
            _ => 0.0,
        };
        Ok(GSync { gait, struck_at: int("t")?, struck_power: power, lost: int("l").unwrap_or(0), flags: int("f").unwrap_or(0) })
    },
};

/// A chave do anexo da passada (registrada uma vez, lida pelo servidor e pelo desenho).
pub static GAIT_KEY: std::sync::OnceLock<AttachmentKey<GSync>> = std::sync::OnceLock::new();

pub fn register_gait(r: &mut dyn Registrar) {
    if let Ok(k) = r.register_attachment_type(AttachmentDescriptor::new("rim:kaiju_gait", GSync::default).sync(GCODEC)) {
        let _ = GAIT_KEY.set(k);
    }
}
