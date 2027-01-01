# Escuta A/B com o NA Delay3000 1.2.9

Use duas pistas com a mesma entrada e alterne o solo. Comece em 48 kHz, com blocos fixos de 128 amostras, sem normalização ou compensação manual de ganho. Deixe a cauda terminar entre mudanças. No Delayland, use as setas do painel até a posição indicada. No NA VST3, carregue pelo host o arquivo `.vstpreset` com o mesmo nome e prefixo REF. No menu de fábrica do AU, procure o nome em **Black-box Reference**, pois a ordem do host pode mudar.

| Painel | Arquivo NA | Tempo | FB | Pico do primeiro eco | Intervalo entre ecos |
|---|---|---:|---:|---:|---:|
| 09 | REF-1 Vintage Mono | 500 ms | 45 | 500,146 ms | 502,667 ms |
| 10 | REF-2 Mono Space Echo | 283 ms | 48 | 283,125 ms | 285,646 ms |
| 11 | REF-3 Slapback Delay 01 | 97 ms | 0 | 97,146 ms | — |
| 12 | REF-4 Slapback Delay 02 | 107 ms | 0 | 107,146 ms | — |

**Para preparar o NA à mão**, selecione Vintage, Pattern Off, Mix 50%, Offset 0, Grit 0, Smear 0 e High Pass off. Desligue Host Sync, Hold, Modulation, Ducking e Filter. Para isolar os ecos, use Mix 100% no NA e Delay Only no Delayland. Mantenha INPUT ATT em 0 dB e OUT em 60. Os XML originais reativam efeitos adicionais.

Dos 36 XML locais, nove usam Vintage com Pattern Off. Cinco exigem offset estéreo, incluindo as duas variantes Stereo, Stereo Tape Delay e dois programas Max Belladonna. Os quatro restantes permitem comparar um único tempo livre. O XML Vintage Mono deixa Time vazio e a instância nova informa 500 ms. O manual Nembrini, pp. 2–4, distingue as vozes e descreve os efeitos adicionais.

## Evidências e limites

- **[black-box]** A 48 kHz e 283 ms, os intervalos com blocos de 128, 512 e 8192 foram 13711, 14095 e 21775 amostras. Subtraindo o bloco, sobram sempre 13583. Fica refutada a hipótese de atraso fixo adicional de 170,5 ms. A escrita normalizada do tempo confirmou 107 ms em REF-4. A grade de 3 ms do setter do Pedalboard causava a leitura de 108 ms.
- **[black-box]** Mix 50% soma 0,75 do sinal direto e 0,75 do efeito. O eco tem polaridade invertida e resposta assimétrica. O ganho de realimentação de pequenos sinais acompanha FB/100. O ganho de pico do impulso inclui a não linearidade.
- **[INFER]** O modelo usa uma linha com realimentação antes da coloração. A retificação de 32 senos estima a magnitude do filtro de entrada. Atribuímos a ele fase mínima. A curva usa 43 pontos de degraus bipolares. A resposta a impulsos opostos separa o FIR de saída, seguido de bloqueio DC a 10 Hz. Em 176,4 e 192 kHz usamos entrada plana. Com o filtro só na saída, o pior resíduo de ruído a 96 kHz era −33,11 dB. A divisão levou esse valor a −57,10 dB.
- **[DESIGN]** Vintage Reference é salvo nos quatro programas. Desligue esse parâmetro no host para ouvir o circuito Roland com os mesmos controles. Os outros 24 programas mantêm o circuito. MOD, HOLD, FILTER, ×2, UNIGAIN −20, expansão de tempo e taxas fora das seis medidas retornam ao circuito e a troca de motor limpa a cauda. O retorno REF usa o tamanho do bloco atual limitado a 16384 amostras.
- **Não verificado** nesta etapa o SDE-3000 físico, automação durante a cauda, blocos variáveis, equivalência perceptiva ou reprodução integral dos efeitos extras do NA.

## Medições de 31/12/2026

Resíduo em dB relativo à referência, calculado como `20 log10(||Delayland − NA||₂ / ||NA||₂)`, sem alinhar, inverter ou ajustar ganho. Quanto mais negativo, menor a diferença.

No renderizador, a 48 kHz e 128 amostras, os piores resíduos só do efeito foram −60,36 dB no impulso a −20 dBFS e −63,22 dB nos bursts de 1 kHz a −30, −18 e −6 dBFS. A correlação mínima foi 0,9999997 com sete casas. Em REF-2 a diferença RMS do primeiro eco foi inferior a 0,01 dB nos pontos de 100 Hz a 10 kHz, +0,06 dB a 12 kHz e +0,72 dB a 16 kHz. Nesse último ponto o NA já estava em −77,57 dBFS.

Nos VST3 compilados, usamos 250 ms de ruído independente por canal, desvio padrão 0,13, semente 3000, com cerca de dois segundos de captura. A tabela mostra o pior resultado entre canais, blocos e programas. Os [56 resultados](AB-vst.tsv) incluem os dois canais.

| kHz | Blocos | Só efeito | Mix 50% |
|---:|---:|---:|---:|
| 44,1 | 512 | −50,22 | −66,11 |
| 48 | 128 e 8192 | −51,02 | −67,42 |
| 88,2 | 256 | −56,35 | −75,08 |
| 96 | 512 | −57,10 | −75,82 |
| 176,4 | 256 | −58,54 | −79,57 |
| 192 | 1024 | −60,67 | −82,01 |

Uma varredura adicional fora dos quatro presets testou tempos de 97, 283, 500 e 1000 ms, com FEEDBACK 0, 25, 45, 60 e 80. Em cada combinação, três segundos de ruído independente por canal foram comparados a 48 kHz, bloco de 128, em Delay Only; ambos os plugins confirmaram a leitura exata dos parâmetros. Os 20 pares passaram o limite de −48 dB, com resíduos de −50,62 a −53,62 dB. A transferência identificada generaliza nesses tempos e níveis de feedback em pequeno sinal; modulação, FILTER, ×2 e comportamento não linear de cauda continuam fora deste resultado.

## Reprodução

Em macOS com o NA local, Python 3.11+, Pedalboard, NumPy e SciPy, execute na raiz. A opção de exportação grava os quatro estados locais do NA e os recarrega em instâncias novas. O script confere todos os parâmetros porque o NA pode serializar valores antigos no host sem janela.

```sh
cargo build --release --bin delayland-render
python3 tools/compare_reference_proxy.py --tone-sweep
cargo truce build --vst3
python3 tools/check_reference_vst.py --export "$HOME/Music/Delayland AB/NA Delay3000"
python3 tools/check_reference_vst.py --parameter-sweep
```

Os pares WAV ficam em `target/reference-captures`. Apenas para refazer a identificação, `python3 tools/identify_vintage.py` regenera `src/dsp/vintage_data.rs` antes da compilação.
